use super::*;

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
    assert_eq!(
        render("x ::element[tag=auto]{y} z"),
        "<p>x <span>y</span> z</p>\n"
    );
    assert_eq!(
        render("::element tag=auto inline=on:\n  y\n"),
        "<span>y</span>"
    );
}

#[test]
fn element_validates_tags_attributes_and_empty_content() {
    for source in [
        "::element tag=script:\n  bad\n",
        "::element tag=div bogus=1:\n  bad\n",
        "::element tag=div:\n",
        "::element tag=div scope=row:\n  bad\n",
        "::element \"aria-x\\\" onclick=\\\"alert(1)\"=v:\n  bad\n",
        "::element \"data-orionml-x\\\" onload=\\\"alert(1)\"=v:\n  bad\n",
    ] {
        let html = render(source);
        assert!(
            html.contains("orionml-template--problem"),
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
            html.contains("orionml-template--problem"),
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
    assert!(render("::text:\n").contains("orionml-template--problem"));
    assert!(render("::inline:\n  a\n\n  b\n").contains("orionml-template--problem"));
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
            .contains("orionml-template--problem")
    );
    assert!(
        render("::if condition-exist=x unknown=y:\n  [then]\n    x\n")
            .contains("orionml-template--problem")
    );
}

#[test]
fn if_supports_elseif_branches_in_order() {
    let mut parser = Parser::new();
    parser.define_variable("kind", "b").unwrap();
    let source = concat!(
        "::if condition-equals={{kind}} value=a:\n",
        "  [then]\n",
        "    A\n",
        "  [elseif condition-equals={{kind}} value=b]\n",
        "    B\n",
        "  [elseif condition-equals={{kind}} value=c]\n",
        "    C\n",
        "  [else]\n",
        "    D\n",
    );
    let html = render_html(&parser.parse(source));
    assert!(html.contains("<p>B</p>"), "{html}");
    assert!(!html.contains("<p>A</p>"), "{html}");

    for (value, expected) in [("a", "A"), ("c", "C"), ("other", "D")] {
        let mut parser = Parser::new();
        parser.define_variable("kind", value).unwrap();
        let html = render_html(&parser.parse(source));
        assert!(html.contains(&format!("<p>{expected}</p>")), "{html}");
    }

    let mut parser = Parser::new();
    parser.define_variable("present", "yes").unwrap();
    let html = render_html(&parser.parse(concat!(
        "::if condition-defined={{?missing}}:\n",
        "  [then]\n",
        "    no\n",
        "  [elseif condition-exist={{present}}]\n",
        "    fallback-ok\n",
    )));
    assert!(html.contains("fallback-ok"), "{html}");
}

#[test]
fn if_validates_elseif_section_structure() {
    for source in [
        "::if condition-exist=x:\n  [elseif condition-exist=y]\n    y\n  [then]\n    x\n",
        "::if condition-exist=x:\n  [then]\n    x\n  [else]\n    e\n  [elseif condition-exist=y]\n    y\n",
        "::if condition-exist=x:\n  [then]\n    x\n  [elseif]\n    y\n",
        "::if condition-exist=x:\n  [then]\n    x\n  [elseif bogus=1]\n    y\n",
        "::if condition-exist=x:\n  [then]\n    x\n  [elseif condition-equals=y]\n    y\n",
        "::if condition-exist=x:\n  [then]\n    x\n  [elseif condition-exist=y condition-exist=z]\n    y\n",
        "::if condition-exist=x:\n  [then]\n    x\n  [else]\n    e1\n  [else]\n    e2\n",
    ] {
        let html = render(source);
        assert!(
            html.contains("orionml-template--problem"),
            "{source}: {html}"
        );
    }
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
    assert!(render(required).contains("orionml-template--problem"));

    let duplicate = "::each as=item as=x:\n  [__template__]\n    x\n  [__data__]\n";
    assert!(render(duplicate).contains("orionml-template--problem"));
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
    assert!(render(bad).contains("orionml-template--problem"));
}

#[test]
fn problem_emits_diagnostics_without_echoing_body() {
    let html = render("::problem name=sample why=\"broken input\":\n  hidden body\n");
    assert!(html.contains("orionml-template--problem"), "{html}");
    assert!(html.contains("broken input"), "{html}");
    assert!(!html.contains("hidden body"), "{html}");
    assert_eq!(
        render("::problem{inline detail}"),
        "<p><span class=\"orionml-inline-error\">Inline content problem: inline detail</span></p>\n"
    );
    let bad = render("::problem what=1:\n  x\n");
    assert!(bad.contains("orionml-template--problem"), "{bad}");
}

#[test]
fn guard_is_transparent_on_success_and_collapses_on_error() {
    assert_eq!(render("::guard:\n  good\n"), "<p>good</p>\n");
    let html = render("::guard:\n  before\n  ::problem why=\"broken row\":\n  after\n");
    assert!(!html.contains("before"), "{html}");
    assert!(!html.contains("after"), "{html}");
    assert!(html.contains("broken row"), "{html}");
    assert_eq!(
        html.matches("orionml-template--problem").count(),
        1,
        "{html}"
    );

    let nested = render(
        "::guard:\n  outer\n  ::guard:\n    inner\n    ::problem why=\"inner bad\":\n  tail\n",
    );
    assert!(!nested.contains("outer"), "{nested}");
    assert!(!nested.contains("tail"), "{nested}");
    assert_eq!(
        nested.matches("orionml-template--problem").count(),
        1,
        "{nested}"
    );
    assert!(nested.contains("inner bad"), "{nested}");
}

#[test]
fn block_parameters_are_validated_consistently() {
    for source in [
        "::mermaid bogus=1:\n  graph TD;\n",
        "::math bogus=1:\n  x\n",
        "::demo bogus=1:\n  x\n",
        "::code lang=rust lang=python:\n  x\n",
        "::code bogus=1:\n  x\n",
        "::image bogus=1:\n  /x.png\n",
        "::image alt=a alt=b:\n  /x.png\n",
        "::video bogus=1:\n  /x.mp4\n",
        "::svg bogus=1:\n  <svg></svg>\n",
        "::css x=1 x=2:\n  .a {}\n",
        "::js x=1 x=2:\n  x()\n",
        "::html x=1 x=2:\n  <p>x</p>\n",
        "::includeonly bogus=1:\n  x\n",
        "::noinclude bogus=1:\n  x\n",
        "::guard bogus=1:\n  x\n",
        "::text bogus=1:\n  x\n",
        "::inline bogus=1:\n  x\n",
    ] {
        let html = render(source);
        assert!(
            html.contains("orionml-template--problem"),
            "{source:?}: {html}"
        );
    }

    let rendered = render_report(&parse("::css color=red: \n  .a { color: {{color}}; }\n"));
    assert_eq!(rendered.styles, vec![".a { color: red; }"]);
}

#[test]
fn variants_render_choice_and_theme_protocols() {
    let choice = render(
        "::variants control=choice group=tabs default=1 class=tabs bar-class=bar button-class=tab button-on-class=on panel-class=panel:\n  [甲]\n    one\n  [乙]\n    two\n",
    );
    assert!(choice.contains("class=\"tabs\""), "{choice}");
    assert!(choice.contains("data-orionml-group=\"tabs-1\""), "{choice}");
    assert!(
        choice.contains("data-orionml-control=\"choice\""),
        "{choice}"
    );
    assert!(choice.contains("data-orionml-default=\"1\""), "{choice}");
    assert!(choice.contains("role=\"tablist\""), "{choice}");
    assert!(choice.contains("class=\"tab on\""), "{choice}");
    assert!(choice.contains("data-orionml-label=\"甲\""), "{choice}");
    assert!(
        choice.contains("data-orionml-panel=\"0\" hidden=\"hidden\""),
        "{choice}"
    );
    assert!(choice.contains("data-orionml-panel=\"1\">"), "{choice}");

    let theme = render(
        "::variants control=theme group=theme panel-class=part panel-variant-class:\n  [light]\n    L\n  [dark]\n    D\n  [both]\n    B\n",
    );
    assert!(theme.contains("data-orionml-group=\"theme-1\""), "{theme}");
    assert!(theme.contains("data-orionml-control=\"theme\""), "{theme}");
    assert!(theme.contains("data-orionml-value=\"light\""), "{theme}");
    assert!(theme.contains("data-orionml-value=\"dark\""), "{theme}");
    assert!(theme.contains("data-orionml-value=\"*\""), "{theme}");
    assert!(theme.contains("part part--light"), "{theme}");
    assert!(!theme.contains("role=\"tablist\""), "{theme}");

    let bad = render("::variants control=choice default=9:\n  [a]\n    A\n");
    assert!(bad.contains("orionml-template--problem"), "{bad}");
}
