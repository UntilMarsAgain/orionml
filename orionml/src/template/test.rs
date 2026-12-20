use crate::render::render_html;
use crate::{Parser, parse};

fn render(source: &str) -> String {
    render_html(&parse(source))
}

#[test]
fn element_renders_blocks_and_inline_tags() {
    assert_eq!(
        render("::element tag=aside class=\"note box\" aria-label=note:\n  **hi**\n"),
        "<aside class=\"note box\" aria-label=\"note\">\n<p><strong>hi</strong></p>\n</aside>\n"
    );
    assert_eq!(
        render("::element tag=span inline=on:\n  **hi**\n"),
        "<span><strong>hi</strong></span>"
    );
    assert_eq!(
        render(
            "::element tag=table:\n  ::element tag=tr:\n    ::element tag=td colspan=2:\n      cell\n"
        ),
        "<table>\n<tr>\n<td colspan=\"2\">\n<p>cell</p>\n</td>\n</tr>\n</table>\n"
    );
    assert_eq!(
        render("::element tag=auto:\n  one paragraph\n"),
        "<p>one paragraph</p>\n"
    );
}

#[test]
fn element_validates_tags_attributes_and_empty_content() {
    for source in [
        "::element tag=script:\n  bad\n",
        "::element tag=div bogus=1:\n  bad\n",
        "::element tag=div:\n",
        "::element tag=div scope=row:\n  bad\n",
    ] {
        let html = render(source);
        assert!(
            html.contains("mdpp-template--problem"),
            "{source:?}: {html}"
        );
    }
}

#[test]
fn style_builds_validated_declarations_and_custom_properties() {
    let html = render(
        "::style tag=div class=box color=#0055a4 --gap=1.5rem --accent-bg=#112233:\n  **x**\n",
    );
    assert!(html.contains("class=\"box\""), "{html}");
    assert!(
        html.contains(
            "style=\"background: #0055a4; color: #f5f5f5; --gap: 1.5rem; --accent-bg: #112233; --accent-fg: #f5f5f5;\""
        ),
        "{html}"
    );
    assert!(html.contains("<strong>x</strong>"), "{html}");

    let html = render(
        "::style --accent-fg=auto --accent-bg=#ffffff height=120px rounded=off mini:\n  x\n",
    );
    assert!(html.contains("min-height: 120px;"), "{html}");
    assert!(html.contains("border-radius: 0;"), "{html}");
    assert!(html.contains("font-size: 0.9em;"), "{html}");
    assert!(html.contains("--accent-fg: #101010;"), "{html}");
    assert!(html.contains("--accent-bg: #ffffff;"), "{html}");
}

#[test]
fn style_rejects_invalid_colors_and_unknown_parameters() {
    for source in [
        "::style color=red:\n  x\n",
        "::style --bad=url(x):\n  x\n",
        "::style nope=1:\n  x\n",
        "::style color=#fff text=red:\n  x\n",
    ] {
        let html = render(source);
        assert!(
            html.contains("mdpp-template--problem"),
            "{source:?}: {html}"
        );
    }
}

#[test]
fn text_and_inline_control_inline_rendering() {
    assert_eq!(
        render("::text:\n  <b>**not**</b>\n"),
        "&lt;b&gt;**not**&lt;/b&gt;\n"
    );
    assert_eq!(
        render("::inline:\n  **hi** and `code`\n"),
        "<strong>hi</strong> and <code>code</code>\n"
    );
    assert_eq!(
        render("::element tag=p inline=on:\n  ::text:\n    <x>\n"),
        "<p>&lt;x&gt;</p>\n"
    );
    assert!(render("::text:\n").contains("mdpp-template--problem"));
    assert!(render("::inline:\n  a\n\n  b\n").contains("mdpp-template--problem"));
}

#[test]
fn if_selects_branches_and_evaluates_conditions() {
    assert_eq!(
        render("::if condition-defined={{?missing}}:\n  [then]\n    yes\n  [else]\n    no\n"),
        "<p>no</p>\n"
    );
    assert_eq!(
        render("::if condition-exist={{?missing}}:\n  [then]\n    bad\n  [else]\n    fallback\n"),
        "<p>fallback</p>\n"
    );

    let mut parser = Parser::new();
    parser.define_variable("val", "warning").unwrap();
    parser.define_variable("empty", "").unwrap();
    let cases = [
        (
            "::if condition-empty={{empty}}:\n  [then]\n    empty-ok\n",
            "empty-ok",
        ),
        (
            "::if condition-exist={{val}}:\n  [then]\n    exist-ok\n",
            "exist-ok",
        ),
        (
            "::if condition-equals={{val}} value=warning:\n  [then]\n    equals-ok\n",
            "equals-ok",
        ),
        (
            "::if condition-prefix={{val}} value=warn:\n  [then]\n    prefix-ok\n",
            "prefix-ok",
        ),
        (
            "::if condition-yes={{val}}:\n  [then]\n    no\n  [else]\n    yes-no\n",
            "yes-no",
        ),
        (
            "::if condition-defined={{val}} condition-not:\n  [then]\n    no\n  [else]\n    not-ok\n",
            "not-ok",
        ),
    ];
    for (source, expected) in cases {
        let html = render_html(&parser.parse(source));
        assert!(html.contains(expected), "{source}: {html}");
    }

    assert!(
        render("::if condition-equals={{val}}:\n  [then]\n    x\n")
            .contains("mdpp-template--problem")
    );
    assert!(
        render("::if condition-exist=x unknown=y:\n  [then]\n    x\n")
            .contains("mdpp-template--problem")
    );
}

#[test]
fn each_iterates_sections_and_exposes_item_metadata() {
    let source = "::each as=item:\n  [__template__]\n    ::text\n      {{item.index}}/{{item.count}} {{item.label}} {{item.first}} {{item.last}} {{item.body}}\n  [__data__]\n    [alpha]\n      one\n    [beta]\n      two\n";
    let html = render(source);
    assert!(html.contains("0/2 alpha yes  one"), "{html}");
    assert!(html.contains("1/2 beta  yes two"), "{html}");

    let filtered = "::each only=beta as=item:\n  [__template__]\n    ::text\n      {{item.label}}\n  [__data__]\n    [alpha]\n      one\n    [beta]\n      two\n";
    let html = render(filtered);
    assert!(html.contains("beta"), "{html}");
    assert!(!html.contains("alpha"), "{html}");

    let required = "::each required:\n  [__template__]\n    x\n  [__data__]\n";
    assert!(render(required).contains("mdpp-template--problem"));

    let duplicate = "::each as=item as=x:\n  [__template__]\n    x\n  [__data__]\n";
    assert!(render(duplicate).contains("mdpp-template--problem"));
}

#[test]
fn each_child_scope_sees_parent_globals() {
    let mut parser = Parser::new();
    parser.define_variable("version", "1.2.3").unwrap();
    let html = render_html(&parser.parse(
        "::each as=item:\n  [__template__]\n    ::text\n      {{item.label}}={{version}}\n  [__data__]\n    [alpha]\n      body\n",
    ));
    assert!(html.contains("alpha=1.2.3"), "{html}");
}

#[test]
fn rows_splits_cells_with_max_and_metadata() {
    let source = "::rows max=2 as=cell:\n  [__template__]\n    ::text\n      {{cell.0}}|{{cell.1}}|{{cell.count}}|{{cell.index}}|{{cell.first}}\n  [__data__]\n    a | b | c\n    d | e\n";
    let html = render(source);
    assert!(html.contains("a|b | c|2|0|yes"), "{html}");
    assert!(html.contains("d|e|2|1|"), "{html}");

    let bad = "::rows max=0:\n  [__template__]\n    x\n  [__data__]\n    a\n";
    assert!(render(bad).contains("mdpp-template--problem"));
}

#[test]
fn problem_emits_diagnostics_without_echoing_body() {
    let html = render("::problem name=sample why=\"broken input\":\n  hidden body\n");
    assert!(html.contains("mdpp-template--problem"), "{html}");
    assert!(html.contains("broken input"), "{html}");
    assert!(!html.contains("hidden body"), "{html}");
    assert_eq!(
        render("::problem{inline detail}"),
        "<p><span class=\"mdpp-inline-error\">Inline content problem: inline detail</span></p>\n"
    );
    let bad = render("::problem what=1:\n  x\n");
    assert!(bad.contains("mdpp-template--problem"), "{bad}");
}

#[test]
fn guard_is_transparent_on_success_and_collapses_on_error() {
    assert_eq!(render("::guard:\n  good\n"), "<p>good</p>\n");
    let html = render("::guard:\n  before\n  ::problem why=\"broken row\":\n  after\n");
    assert!(!html.contains("before"), "{html}");
    assert!(!html.contains("after"), "{html}");
    assert!(html.contains("broken row"), "{html}");
    assert_eq!(html.matches("mdpp-template--problem").count(), 1, "{html}");

    let nested = render(
        "::guard:\n  outer\n  ::guard:\n    inner\n    ::problem why=\"inner bad\":\n  tail\n",
    );
    assert!(!nested.contains("outer"), "{nested}");
    assert!(!nested.contains("tail"), "{nested}");
    assert_eq!(
        nested.matches("mdpp-template--problem").count(),
        1,
        "{nested}"
    );
    assert!(nested.contains("inner bad"), "{nested}");
}

#[test]
fn variants_render_choice_and_theme_protocols() {
    let choice = render(
        "::variants control=choice group=tabs default=1 class=tabs bar-class=bar button-class=tab button-on-class=on panel-class=panel:\n  [甲]\n    one\n  [乙]\n    two\n",
    );
    assert!(choice.contains("class=\"tabs\""), "{choice}");
    assert!(choice.contains("data-mdpp-group=\"tabs-1\""), "{choice}");
    assert!(choice.contains("data-mdpp-control=\"choice\""), "{choice}");
    assert!(choice.contains("data-mdpp-default=\"1\""), "{choice}");
    assert!(choice.contains("role=\"tablist\""), "{choice}");
    assert!(choice.contains("class=\"tab on\""), "{choice}");
    assert!(choice.contains("data-mdpp-label=\"甲\""), "{choice}");
    assert!(
        choice.contains("data-mdpp-panel=\"0\" hidden=\"hidden\""),
        "{choice}"
    );
    assert!(choice.contains("data-mdpp-panel=\"1\">"), "{choice}");

    let theme = render(
        "::variants control=theme group=theme panel-class=part panel-variant-class:\n  [light]\n    L\n  [dark]\n    D\n  [both]\n    B\n",
    );
    assert!(theme.contains("data-mdpp-group=\"theme-1\""), "{theme}");
    assert!(theme.contains("data-mdpp-control=\"theme\""), "{theme}");
    assert!(theme.contains("data-mdpp-value=\"light\""), "{theme}");
    assert!(theme.contains("data-mdpp-value=\"dark\""), "{theme}");
    assert!(theme.contains("data-mdpp-value=\"*\""), "{theme}");
    assert!(theme.contains("part part--light"), "{theme}");
    assert!(!theme.contains("role=\"tablist\""), "{theme}");

    let bad = render("::variants control=choice default=9:\n  [a]\n    A\n");
    assert!(bad.contains("mdpp-template--problem"), "{bad}");
}

#[test]
fn callout_family_and_fold_render_expected_shapes() {
    let note = render("::note title=注意:\n  body **text**\n");
    assert!(note.contains("mdpp-callout mdpp-callout--note"), "{note}");
    assert!(note.contains("mdpp-callout__mark"), "{note}");
    assert!(note.contains("注意"), "{note}");
    assert!(note.contains("<strong>text</strong>"), "{note}");

    let fold = render("::note collapsible=closed title=折叠:\n  body\n");
    assert!(
        fold.contains("<details class=\"mdpp-callout__details\">"),
        "{fold}"
    );
    assert!(
        fold.contains("<summary class=\"mdpp-callout__title\">"),
        "{fold}"
    );
    assert!(fold.contains("mdpp-callout__mark"), "{fold}");

    let tip = render("::tip:\n  t\n");
    assert!(tip.contains("mdpp-callout--tip"), "{tip}");
    let warning = render("::warning:\n  w\n");
    assert!(warning.contains("mdpp-callout--warning"), "{warning}");
    let danger = render("::danger:\n  d\n");
    assert!(danger.contains("mdpp-callout--danger"), "{danger}");
    let error = render("::error:\n  e\n");
    assert!(error.contains("mdpp-callout--error"), "{error}");

    let standalone_fold = render("::fold title=更多 open=open:\n  folded\n");
    assert!(
        standalone_fold.contains("<details class=\"mdpp-fold\" open=\"\">"),
        "{standalone_fold}"
    );
    assert!(
        standalone_fold.contains("<summary class=\"mdpp-fold--custom\">更多</summary>"),
        "{standalone_fold}"
    );
}

#[test]
fn layout_standard_templates_render() {
    let aside = render("::aside title=旁注 align=left:\n  content\n");
    assert!(
        aside.contains("class=\"mdpp-aside mdpp-aside--left\""),
        "{aside}"
    );
    assert!(aside.contains("mdpp-aside__title"), "{aside}");

    let banner = render("::banner text=\"**标题**\" color=#0055a4:\n");
    assert!(banner.contains("mdpp-banner--tinted"), "{banner}");
    assert!(banner.contains("<strong>标题</strong>"), "{banner}");
    assert!(
        !banner
            .split("</style>")
            .last()
            .unwrap_or(&banner)
            .contains("border-radius: 0;"),
        "{banner}"
    );

    let hatnote = render("::hatnote icon=★ title=另见 color=#0055a4:\n  body\n");
    assert!(hatnote.contains("mdpp-hatnote__icon"), "{hatnote}");
    assert!(
        hatnote.contains("--mdpp-hatnote-accent: #0055a4;"),
        "{hatnote}"
    );

    let quote = render("::quote origin=某人:\n  body\n");
    assert!(
        quote.contains("<blockquote class=\"mdpp-quote\">"),
        "{quote}"
    );
    assert!(quote.contains("— 某人"), "{quote}");

    let title = render("::title text=大标题 color=#123456:\n");
    assert!(title.contains("class=\"mdpp-title-block\""), "{title}");
    assert!(title.contains("color: #123456;"), "{title}");

    let small = render("::small type=inline:\n  small **text**\n");
    assert!(small.contains("<span class=\"mdpp-small\">"), "{small}");
    assert!(small.contains("<strong>text</strong>"), "{small}");

    let signature = render("::signature:\n  name\n");
    assert!(signature.contains("mdpp-signature"), "{signature}");

    let indent = render("::indent indent=2:\n  body\n");
    assert!(indent.contains("--orionml-indent: 2;"), "{indent}");

    let flatlist = render("::flatlist:\n  * a\n  * b\n");
    assert!(flatlist.contains("mdpp-flatlist mdpp-hlist"), "{flatlist}");
}

#[test]
fn collection_standard_templates_render() {
    let columns = render("::columns:\n  [One]\n    a\n  [Two]\n    b\n");
    assert!(columns.contains("mdpp-columns__col"), "{columns}");
    assert!(columns.contains("One"), "{columns}");

    let fields = render("::fields:\n  作者 | 某人\n  版本 | 0.1.0\n");
    assert!(fields.contains("<table class=\"mdpp-fields\">"), "{fields}");
    assert!(fields.contains("<th>\n作者\n</th>"), "{fields}");
    assert!(fields.contains("<td>\n某人\n</td>"), "{fields}");

    let tabs = render("::tabs default=1:\n  [甲]\n    one\n  [乙]\n    two\n");
    assert!(tabs.contains("mdpp-tabs"), "{tabs}");
    assert!(tabs.contains("data-mdpp-default=\"1\""), "{tabs}");
    assert!(tabs.contains("mdpp-tabs__tab--on"), "{tabs}");

    let theme = render("::theme:\n  [light]\n    L\n  [dark]\n    D\n  [both]\n    B\n");
    assert!(theme.contains("mdpp-theme__part--light"), "{theme}");
    assert!(theme.contains("data-mdpp-value=\"*\""), "{theme}");

    let navbox = render(
        "::navbox title=导航 state=collapsed:\n  [above]\n    上\n  [header]\n    总览\n  [分类]\n    * 一\n  [link 某页|显示]\n    说明\n  [below]\n    下\n",
    );
    assert!(navbox.contains("class=\"mdpp-navbox\""), "{navbox}");
    assert!(navbox.contains("data-mdpp-state=\"collapsed\""), "{navbox}");
    assert!(navbox.contains("mdpp-navbox__toggle"), "{navbox}");
    assert!(navbox.contains("mdpp-navbox__above"), "{navbox}");
    assert!(navbox.contains("mdpp-navbox__below"), "{navbox}");
    assert!(navbox.contains("data-mdpp-doc=\"某页\""), "{navbox}");

    let bad = render("::navbox:\n  [above]\n    only above\n");
    assert!(bad.contains("mdpp-template--problem"), "{bad}");
}

use crate::render::render as render_report;
use crate::template::pages::{MemoryTemplates, TemplatePage};

#[test]
fn embedded_standard_templates_are_orionml_pages_and_can_be_overridden() {
    let parser = Parser::new();
    assert!(matches!(
        parser.template_page("template:note"),
        Some(TemplatePage::Ready(_))
    ));

    let mut pages = MemoryTemplates::new();
    pages.insert("note", "OVERRIDE_NOTE");
    let parser = Parser::new().with_templates(pages.into_pages());
    let html = render_html(&parser.parse("::note:\n  body\n"));
    assert!(html.contains("OVERRIDE_NOTE"), "{html}");
    assert!(!html.contains("mdpp-callout"), "{html}");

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
    let block_inline = render_html(&parser.parse("::badge type=inline:\n  hi\n"));
    assert!(
        block_inline.contains("<span class=\"badge\">hi</span>"),
        "{block_inline}"
    );

    let bad = render_html(&parser.parse("before ::blocky[]{x} after\n"));
    assert!(bad.contains("mdpp-inline-error"), "{bad}");
    assert!(
        bad.contains("inline call returned block-level output"),
        "{bad}"
    );

    let missing = render_html(&parser.parse("::required:\n"));
    assert!(missing.contains("mdpp-inline-error"), "{missing}");
    assert!(missing.contains("title"), "{missing}");
    let invalid_type = render_html(&parser.parse("::badge type=wat:\n  hi\n"));
    assert!(
        invalid_type.contains("mdpp-template--problem"),
        "{invalid_type}"
    );
    let inline_type = render_html(&parser.parse("::badge[type=block]{hi}\n"));
    assert!(inline_type.contains("mdpp-inline-error"), "{inline_type}");
}

#[test]
fn template_pages_preserve_inserted_parameter_text_and_reindent_body() {
    let mut pages = MemoryTemplates::new();
    pages.insert("echo", "::element tag=div:\n  {{?value}}\n");
    pages.insert("wrap", "::element tag=section:\n  {{body}}\n");
    let parser = Parser::new().with_templates(pages.into_pages());

    let html = render_html(&parser.parse("::echo value=\"literal \\{{missing}}\":\n"));
    assert!(html.contains("{{missing}}"), "{html}");
    assert!(!html.contains("mdpp-template--problem"), "{html}");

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
    assert!(missing.contains("mdpp-template--problem"), "{missing}");
    assert!(missing.contains("nope"), "{missing}");
    let unreadable = render_html(&parser.parse("::locked:\n"));
    assert!(unreadable.contains("needs a password"), "{unreadable}");
}

#[test]
fn standard_template_css_is_collected_once_in_first_use_order() {
    let rendered = render_report(&parse(
        "::fold title=more:\n  folded\n\n::note:\n  one\n\n::note:\n  two\n\n::tip:\n  tip\n",
    ));
    let fold = rendered
        .styles
        .iter()
        .filter(|css| css.contains(".mdpp-fold"))
        .count();
    let callout = rendered
        .styles
        .iter()
        .filter(|css| css.contains(".mdpp-callout"))
        .count();
    assert_eq!(fold, 1, "{:?}", rendered.styles);
    assert_eq!(callout, 1, "{:?}", rendered.styles);
    let fold_pos = rendered
        .styles
        .iter()
        .position(|css| css.contains(".mdpp-fold"))
        .unwrap();
    let callout_pos = rendered
        .styles
        .iter()
        .position(|css| css.contains(".mdpp-callout"))
        .unwrap();
    assert!(fold_pos < callout_pos, "{:?}", rendered.styles);
    assert_eq!(rendered.html.matches("mdpp-callout--note").count(), 2);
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
    assert!(!loops.contains("loop-hidden"), "{loops}");
    assert!(loops.contains("loop-visible"), "{loops}");

    let bad = render_html(&parse("::noinclude why=x:\n  body\n"));
    assert!(bad.contains("mdpp-template--problem"), "{bad}");
}

#[test]
fn body_is_late_bound_with_the_caller_lexical_environment() {
    let mut pages = MemoryTemplates::new();
    pages.insert("card", "{{name}} / {{body}} / {{@name}}");
    pages.insert("inline-card", "Prefix: {{body}}");
    pages.insert(
        "loop-card",
        "::each:\n  [__template__]\n    {{@item.body}}\n  [__data__]\n    [row]\n      {{body}}\n",
    );
    pages.insert(
        "row-card",
        "::rows:\n  [__template__]\n    {{@row.0}}\n  [__data__]\n    {{body}}\n",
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
fn template_prefix_and_global_recursion_limit_are_diagnosed() {
    let html = render_html(&parse("::template:note:\n  prefixed call\n"));
    assert!(html.contains("mdpp-callout--note"), "{html}");
    assert!(html.contains("prefixed call"), "{html}");

    let mut pages = MemoryTemplates::new();
    pages.insert("loop", "::loop:\n");
    let parser = Parser::new().with_templates(pages.into_pages());
    let rec = render_html(&parser.parse("::loop:\n"));
    assert!(rec.contains("mdpp-template--problem"), "{rec}");
    assert!(rec.contains("block nesting exceeds 64 layers"), "{rec}");
    assert!(
        rec.contains("<code class=\"mdpp-template__name\">loop</code>"),
        "{rec}"
    );
}
