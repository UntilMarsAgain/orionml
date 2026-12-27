use super::*;

#[test]
fn embedded_standard_templates_are_orionml_pages_and_can_be_overridden() {
    let parser = Parser::new();
    assert!(matches!(
        parser.template_page("template:aside"),
        Some(TemplatePage::Ready(_))
    ));
    assert!(matches!(
        parser.template_page("template:callout"),
        Some(TemplatePage::Ready(_))
    ));
    assert!(matches!(
        parser.template_page("template:base-callout"),
        Some(TemplatePage::Ready(_))
    ));
    assert!(parser.template_page("template:note").is_none());

    let mut pages = MemoryTemplates::new();
    pages.insert("aside", "OVERRIDE_ASIDE");
    let parser = Parser::new().with_templates(pages.into_pages());
    let html = render_html(&parser.parse("::aside:\n  body\n"));
    assert!(html.contains("OVERRIDE_ASIDE"), "{html}");
    assert!(!html.contains("orionml-aside"), "{html}");

    // Native blocks stay ahead of template pages with the same name.
    let mut pages = MemoryTemplates::new();
    pages.insert("element", "NOT_USED");
    let mut parser = Parser::new();
    parser.set_templates(pages.into_pages());
    let html = render_html(&parser.parse("::element tag=div:\n  native\n"));
    assert!(html.contains("<div>"), "{html}");
    assert!(!html.contains("NOT_USED"), "{html}");
}

#[test]
fn nested_demo_recursion_is_bounded_by_render_depth() {
    let mut pages = MemoryTemplates::new();
    pages.insert("loop-demo", "::demo:\n  ::loop-demo:\n");
    let parser = Parser::new().with_templates(pages.into_pages());
    let tree = parser.parse("::loop-demo:\n");
    let context = crate::render::RenderContext::new()
        .with_parser(parser)
        .with_max_render_depth(6);
    let rendered = crate::render::render_with(&tree, &context);
    assert!(
        rendered.html.contains("nested rendering exceeds 6 levels"),
        "{}",
        rendered.html
    );
    assert!(rendered.problems.misused >= 1, "{:?}", rendered.problems);
}

#[test]
fn template_pages_support_parameters_body_types_and_late_refs() {
    let mut pages = MemoryTemplates::new();
    pages.insert(
        "card",
        "::style class=\"card {{?class}}\" color={{?color}}:\n  **{{?title}}**\n\n  {{body}}\n",
    );
    pages.insert(
        "badge",
        "::element tag=span inline=on class=badge:\n  {{body}}\n",
    );
    pages.insert("typed", "{{type}}|{{layout}}\n");
    pages.insert("blocky", "::element tag=div:\n  block\n");
    pages.insert("required", "title={{title}}\n");
    let parser = Parser::new().with_templates(pages.into_pages());

    let html = render_html(&parser.parse("::card title=Hi color=#0055a4:\n  Body **x**\n"));
    assert!(html.contains("class=\"card\""), "{html}");
    assert!(html.contains("background: #0055a4;"), "{html}");
    assert!(html.contains("<strong>Hi</strong>"), "{html}");
    assert!(html.contains("Body <strong>x</strong>"), "{html}");

    let inline = render_html(&parser.parse("before ::badge[]{hi **there**} after\n"));
    assert!(
        inline.contains("before <span class=\"badge\">hi <strong>there</strong></span> after"),
        "{inline}"
    );
    let block_inline = render_html(&parser.parse("::badge layout=inline:\n  hi\n"));
    assert!(
        block_inline.contains("<span class=\"badge\">hi</span>"),
        "{block_inline}"
    );
    let typed = render_html(&parser.parse("::typed type=hello:\n"));
    assert!(typed.contains("hello|block"), "{typed}");
    let typed_inline = render_html(&parser.parse("::typed type=hello layout=inline:\n"));
    assert!(typed_inline.contains("hello|inline"), "{typed_inline}");

    let bad = render_html(&parser.parse("before ::blocky[]{x} after\n"));
    assert!(bad.contains("orionml-inline-error"), "{bad}");
    assert!(
        bad.contains("inline call returned block-level output"),
        "{bad}"
    );

    let missing = render_html(&parser.parse("::required:\n"));
    assert!(missing.contains("orionml-inline-error"), "{missing}");
    assert!(missing.contains("title"), "{missing}");
    let invalid_layout = render_html(&parser.parse("::badge layout=wat:\n  hi\n"));
    assert!(
        invalid_layout.contains("orionml-template--problem"),
        "{invalid_layout}"
    );
    let inline_layout = render_html(&parser.parse("::badge[layout=block]{hi}\n"));
    assert!(
        inline_layout.contains("orionml-inline-error"),
        "{inline_layout}"
    );
}

#[test]
fn template_pages_preserve_inserted_parameter_text_and_reindent_body() {
    let mut pages = MemoryTemplates::new();
    pages.insert("echo", "::element tag=div:\n  {{?value}}\n");
    pages.insert("wrap", "::element tag=section:\n  {{body}}\n");
    let parser = Parser::new().with_templates(pages.into_pages());

    let html = render_html(&parser.parse("::echo value=\"literal \\{{missing}}\":\n"));
    assert!(html.contains("{{missing}}"), "{html}");
    assert!(!html.contains("orionml-template--problem"), "{html}");

    let wrapped = render_html(&parser.parse("::wrap:\n  first\n\n  second\n    continued\n"));
    assert!(wrapped.contains("<p>first</p>"), "{wrapped}");
    assert!(wrapped.contains("<p>second\ncontinued</p>"), "{wrapped}");
}

#[test]
fn template_page_src_and_unreadable_diagnostics_work() {
    let mut pages = MemoryTemplates::new();
    pages.insert("cardstyle", ".from-page { color: teal; }\n");
    pages.insert_unreadable("locked", "needs a password");
    let parser = Parser::new().with_templates(pages.into_pages());

    let rendered = render_report(&parser.parse("::css src=template:cardstyle:\n"));
    assert_eq!(rendered.styles, vec![".from-page { color: teal; }"]);
    let missing = render_html(&parser.parse("::css src=nope:\n"));
    assert!(missing.contains("orionml-template--problem"), "{missing}");
    assert!(missing.contains("nope"), "{missing}");
    let unreadable = render_html(&parser.parse("::locked:\n"));
    assert!(unreadable.contains("needs a password"), "{unreadable}");
}

#[test]
fn standard_template_css_is_collected_once_in_first_use_order() {
    let rendered = render_report(&parse(
        "::fold title=more:\n  folded\n\n::callout type=note:\n  one\n\n::callout type=note:\n  two\n\n::callout type=tip:\n  tip\n",
    ));
    let fold = rendered
        .styles
        .iter()
        .filter(|css| css.contains(".orionml-fold"))
        .count();
    let callout = rendered
        .styles
        .iter()
        .filter(|css| css.contains(".orionml-callout"))
        .count();
    assert_eq!(fold, 1, "{:?}", rendered.styles);
    assert_eq!(callout, 1, "{:?}", rendered.styles);
    let fold_pos = rendered
        .styles
        .iter()
        .position(|css| css.contains(".orionml-fold"))
        .unwrap();
    let callout_pos = rendered
        .styles
        .iter()
        .position(|css| css.contains(".orionml-callout"))
        .unwrap();
    assert!(fold_pos < callout_pos, "{:?}", rendered.styles);
    assert_eq!(rendered.html.matches("orionml-callout--note").count(), 2);
}

#[test]
fn includeonly_and_noinclude_follow_template_context() {
    let source = concat!(
        "::noinclude:\n",
        "  page-only\n\n",
        "::includeonly:\n",
        "  template-only\n\n",
        "shared\n",
    );
    let direct = render_html(&parse(source));
    assert!(direct.contains("page-only"), "{direct}");
    assert!(!direct.contains("template-only"), "{direct}");
    assert!(direct.contains("shared"), "{direct}");

    let mut pages = MemoryTemplates::new();
    pages.insert("panel", source);
    let parser = Parser::new().with_templates(pages.into_pages());
    let included = render_html(&parser.parse("::panel:\n"));
    assert!(!included.contains("page-only"), "{included}");
    assert!(included.contains("template-only"), "{included}");
    assert!(included.contains("shared"), "{included}");

    let top_level_each = render_html(&parse(
        "::each:\n  [__template__]\n    ::includeonly:\n      hidden\n    ::noinclude:\n      visible\n  [__data__]\n    [a]\n      x\n",
    ));
    assert!(!top_level_each.contains("hidden"), "{top_level_each}");
    assert!(top_level_each.contains("visible"), "{top_level_each}");

    let mut pages = MemoryTemplates::new();
    pages.insert(
        "looped",
        "::each:\n  [__template__]\n    ::includeonly:\n      loop-hidden\n    ::noinclude:\n      loop-visible\n  [__data__]\n    [a]\n      x\n",
    );
    let parser = Parser::new().with_templates(pages.into_pages());
    let loops = render_html(&parser.parse("::looped:\n"));
    assert!(loops.contains("loop-hidden"), "{loops}");
    assert!(!loops.contains("loop-visible"), "{loops}");

    let bad = render_html(&parse("::noinclude why=x:\n  body\n"));
    assert!(bad.contains("orionml-template--problem"), "{bad}");
}

#[test]
fn body_is_late_bound_with_the_caller_lexical_environment() {
    let mut pages = MemoryTemplates::new();
    pages.insert("card", "{{name}} / {{body}} / {{name}}");
    pages.insert("inline-card", "Prefix: {{body}}");
    pages.insert(
        "loop-card",
        "::each:\n  [__template__]\n    {{item.body}}\n  [__data__]\n    [row]\n      {{body}}\n",
    );
    pages.insert(
        "row-card",
        "::rows:\n  [__template__]\n    {{row.0}}\n  [__data__]\n    {{body}}\n",
    );
    pages.insert(
        "variant-card",
        "::variants control=choice group=x:\n  {{body}}\n",
    );
    let mut parser = Parser::new().with_templates(pages.into_pages());
    parser.define_variable("name", "Caller").unwrap();

    let html = render_html(&parser.parse("::card name=Template:\n  body {{name}}\n"));
    assert!(html.contains("Template /"), "{html}");
    assert!(html.contains("body Caller"), "{html}");
    assert!(!html.contains("body Template"), "{html}");
    assert!(html.contains("/ Template"), "{html}");
    assert!(html.contains("body Caller"), "{html}");

    let inline = render_html(&parser.parse("::inline-card name=Template:\n  body {{name}}\n"));
    assert!(inline.contains("Prefix: body Caller"), "{inline}");
    assert!(!inline.contains("body Template"), "{inline}");

    let looped = render_html(&parser.parse("::loop-card name=Template:\n  value {{name}}\n"));
    assert!(looped.contains("value Caller"), "{looped}");
    assert!(!looped.contains("value Template"), "{looped}");

    let rowed = render_html(&parser.parse("::row-card name=Template:\n  row {{name}}\n"));
    assert!(rowed.contains("row Caller"), "{rowed}");
    assert!(!rowed.contains("row Template"), "{rowed}");

    let varied =
        render_html(&parser.parse("::variant-card name=Template:\n  [A]\n    value {{name}}\n"));
    assert!(varied.contains("value Caller"), "{varied}");
    assert!(!varied.contains("value Template"), "{varied}");
}

#[test]
fn loop_data_accepts_parameters_resolved_through_placeholder_references() {
    let mut pages = MemoryTemplates::new();
    pages.insert(
        "list",
        "::each:\n  [__template__]\n    {{item.label}}: {{item.body}}\n  [__data__]\n    {{items}}\n",
    );
    let mut parser = Parser::new().with_templates(pages.into_pages());
    parser
        .define_variable("sections", "[A]\n  one\n[B]\n  two\n")
        .unwrap();
    let html = render_html(&parser.parse("::list items={{sections}}:\n"));
    assert!(html.contains("A: one"), "{html}");
    assert!(html.contains("B: two"), "{html}");
    assert!(!html.contains("orionml-template--problem"), "{html}");
}

#[test]
fn html_markdown_slots_use_the_captured_template_environment() {
    let mut pages = MemoryTemplates::new();
    pages.insert(
        "slot",
        "::html title={{?title}}:\n  <div class=\"raw\">{{title}}</div><markdown>\n  **{{?title}}** {{body}} {{runtime.locale}}\n  </markdown>\n",
    );
    pages.insert(
        "slotjs",
        "::html js:\n  <div><markdown>**{{?title}}**</markdown></div><script>window.slot = 1</script>\n",
    );
    let mut parser = Parser::new().with_templates(pages.into_pages());
    parser.define_variable("name", "Caller").unwrap();
    let rendered = crate::render::render_with(
        &parser.parse("::slot title=Hi:\n  Body {{name}}\n"),
        &crate::render::RenderContext::new().with_parser(parser.clone()),
    );
    for needle in [
        "<div class=\"raw\">Hi</div>",
        "<strong>Hi</strong>",
        "Body Caller",
        "<span data-orionml-runtime=\"locale\"></span>",
    ] {
        assert!(
            rendered.html.contains(needle),
            "missing {needle}: {}",
            rendered.html
        );
    }
    assert!(
        !rendered.html.contains("orionml-template--problem"),
        "{}",
        rendered.html
    );

    let js = crate::render::render_with(
        &parser.parse("::slotjs title=Slot:\n"),
        &crate::render::RenderContext::new().with_parser(parser),
    );
    assert!(js.html.contains("<strong>Slot</strong>"), "{}", js.html);
    assert_eq!(js.scripts.len(), 1, "{:?}", js.scripts);
    assert!(
        js.scripts[0].contains("window.slot = 1"),
        "{:?}",
        js.scripts
    );
}

#[test]
fn dialect_blockquote_alerts_use_the_public_callout_template() {
    let mut pages = MemoryTemplates::new();
    pages.insert(
        "callout",
        "::element tag=aside class=custom-callout:\n  {{?type}}: {{?title}}\n\n  {{body}}\n",
    );
    let parser = Parser::new().with_templates(pages.into_pages());
    let html = render_html(&parser.parse("> [!WARNING] 标题\n> 正文\n"));
    assert!(html.contains("class=\"custom-callout\""), "{html}");
    assert!(html.contains("warning"), "{html}");
    assert!(html.contains("标题"), "{html}");
    assert!(html.contains("正文"), "{html}");
    assert!(!html.contains("orionml-callout--warning"), "{html}");
}

#[test]
fn template_prefix_and_global_recursion_limit_are_diagnosed() {
    let html = render_html(&parse("::template:aside:\n  prefixed call\n"));
    assert!(html.contains("orionml-aside"), "{html}");
    assert!(html.contains("prefixed call"), "{html}");

    let mut pages = MemoryTemplates::new();
    pages.insert("loop", "::loop:\n");
    let parser = Parser::new().with_templates(pages.into_pages());
    let rec = render_html(&parser.parse("::loop:\n"));
    assert!(rec.contains("orionml-template--problem"), "{rec}");
    assert!(rec.contains("block nesting exceeds 64 layers"), "{rec}");
    assert!(
        rec.contains("<code class=\"orionml-template__name\">loop</code>"),
        "{rec}"
    );
}
