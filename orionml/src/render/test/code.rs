use super::*;

#[test]
fn code_template_renders_hints_folding_and_source_links() {
    let html = render_html(&parse(concat!(
        "::code lang=rust lines=on start=10 highlight=\"10-11, 12\" fold=open ",
        "source=https://example.com/a.rs source-text=源码:\n",
        "  fn main() {}\n",
        "  // 注释\n",
        "  // 三\n",
    )));
    assert!(html.contains("<figure class=\"orionml-code\">"), "{html}");
    assert!(html.contains("orionml-code__title\">Code</span>"), "{html}");
    assert!(
        html.contains("href=\"https://example.com/a.rs\" target=\"_blank\" rel=\"noopener noreferrer\">源码</a>"),
        "{html}"
    );
    assert!(
        html.contains("<details class=\"orionml-code__fold\" open=\"open\"><summary class=\"orionml-code__summary\"><span class=\"orionml-code__title\">Code</span><span class=\"orionml-code__actions\">"),
        "{html}"
    );
    assert!(
        html.contains("orionml-code__toggle-closed\">Show code</span><span class=\"orionml-code__toggle-open\">Hide code</span>"),
        "{html}"
    );
    assert!(
        html.contains(
            "<pre class=\"orionml-template-code\" data-orionml-lines=\"on\" data-orionml-line-start=\"10\" data-orionml-highlight=\"10-11,12\"><code class=\"language-rust\">"
        ),
        "{html}"
    );
    assert!(html.contains("fn main() {}"), "{html}");
    assert!(html.contains("// 三"), "{html}");

    let source_only = render_html(&parse("::code source=https://example.com/a.rs:\n  x\n"));
    assert!(
        source_only.contains("<figcaption class=\"orionml-code__head\">"),
        "{source_only}"
    );

    let closed = render_html(&parse("::code fold=on:\n  x\n"));
    assert!(
        closed.contains("<details class=\"orionml-code__fold\">"),
        "{closed}"
    );
    assert!(!closed.contains("open=\"open\""), "{closed}");
    let plain = render_html(&parse("::code lines=on:\n  **not bold**\n"));
    assert!(!plain.contains("<figure"), "{plain}");
    assert!(plain.contains("**not bold**"), "{plain}");
    assert!(!plain.contains("<strong>"), "{plain}");
    let literal = render_html(&parse("::code:\n  fn main() {}\n"));
    assert_eq!(
        literal,
        "<pre class=\"orionml-template-code\"><code>fn main() {}</code></pre>\n"
    );
}

#[test]
fn code_template_rejects_invalid_parameters() {
    for (source, needle) in [
        ("::code fold=maybe:\n  a\n", "fold="),
        ("::code source=javascript:alert(1):\n  a\n", "source="),
        ("::code source=\"\":\n  a\n", "source="),
        ("::code source-text=源码:\n  a\n", "source-text="),
        ("::code lines=maybe:\n  a\n", "lines="),
        ("::code start=0:\n  a\n", "start="),
        ("::code lines=off start=2:\n  a\n", "start="),
        ("::code highlight=\"\":\n  a\n", "highlight="),
        ("::code highlight=1,,2:\n  a\n", "highlight="),
        ("::code highlight=0-1:\n  a\n", "highlight="),
        ("::code highlight=2-1:\n  a\n", "highlight="),
        ("::code highlight=5:\n  a\n", "highlight="),
    ] {
        let html = render_html(&parse(source));
        assert!(
            html.contains("orionml-template--problem"),
            "{source:?}: {html}"
        );
        assert!(html.contains(needle), "{source:?}: {html}");
    }
}

#[test]
fn mermaid_math_and_demo_render_and_validate() {
    let mermaid = render_html(&parse(
        "::mermaid:\n  graph TD;\n    A[开始] --> B{行不行}\n",
    ));
    assert!(
        mermaid.contains("<div class=\"orionml-diagram\">"),
        "{mermaid}"
    );
    assert!(
        mermaid.contains("data-orionml-source=\"graph TD;\n  A[开始] --&gt; B{行不行}\""),
        "{mermaid}"
    );
    assert!(!mermaid.contains("<b>"), "{mermaid}");
    assert!(render_html(&parse("::mermaid:\n")).contains("no diagram found"));

    let math = render_html(&parse("::math:\n  \\frac{a}{b} = c_1 * d\n"));
    assert!(
        math.contains("class=\"orionml-math orionml-math--display\""),
        "{math}"
    );
    assert!(
        math.contains("data-orionml-tex=\"\\frac{a}{b} = c_1 * d\""),
        "{math}"
    );
    assert!(!math.contains("<em>"), "{math}");
    assert!(render_html(&parse("::math:\n")).contains("no formula found"));

    let demo = render_html(&parse("::demo:\n  **粗** 与 `代码`\n"));
    assert!(
        demo.contains("<pre class=\"orionml-template-code\"><code class=\"language-html\">&lt;p&gt;&lt;strong&gt;粗&lt;/strong&gt; 与 &lt;code&gt;代码&lt;/code&gt;&lt;/p&gt;</code></pre>"),
        "{demo}"
    );
    assert!(!demo.contains("<strong>粗</strong>"), "{demo}");

    let nested = render_html(&parse("::demo:\n  ::callout type=note:\n    框里的话\n"));
    assert!(!nested.contains("<div class=\"orionml-callout"), "{nested}");
    assert!(
        nested.contains("orionml-callout orionml-callout--note"),
        "{nested}"
    );
    assert!(render_html(&parse("::demo:\n")).contains("::demo needs something to demonstrate"));
}

#[test]
fn render_recursion_budget_is_independent_of_parser_max_depth() {
    let source = "::demo:\n  ::demo:\n    ::demo:\n      ::demo:\n        inner\n";
    let mut parser = crate::Parser::new();
    parser.max_depth = 3;
    let tree = parser.parse(source);
    let rendered = render_with(&tree, &RenderContext::new().with_parser(parser));
    assert!(
        !rendered.html.contains("nested rendering exceeds"),
        "{}",
        rendered.html
    );
    assert!(rendered.html.contains("inner"), "{}", rendered.html);

    let parser = crate::Parser::new();
    let tree = parser.parse("::demo:\n  ::demo:\n    inner\n");
    let rendered = render_with(
        &tree,
        &RenderContext::new()
            .with_parser(parser)
            .with_max_render_depth(1),
    );
    assert!(
        rendered.html.contains("nested rendering exceeds 1 levels"),
        "{}",
        rendered.html
    );
    assert!(rendered.problems.misused >= 1, "{:?}", rendered.problems);
}

#[test]
fn nested_rendering_uses_parser_configuration_and_shared_resources() {
    let mut parser = crate::Parser::new();
    parser.define_variable("name", "Orion").unwrap();
    let tree = parser.parse("::demo:\n  **{{name}}**\n");
    let rendered = render_with(&tree, &RenderContext::new().with_parser(parser));
    assert!(
        rendered.html.contains("&lt;strong&gt;Orion&lt;/strong&gt;"),
        "{}",
        rendered.html
    );

    let rendered = render_report(&parse(concat!(
        "::html:\n",
        "  <div><markdown>**粗** 与 ::css:\n\n",
        "  .nested { color: red; }\n",
        "  </markdown></div>\n",
    )));
    assert!(
        rendered.html.contains("<strong>粗</strong>"),
        "{}",
        rendered.html
    );
}
