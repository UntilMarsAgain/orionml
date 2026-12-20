use super::{LinkResolver, RenderContext, ResolvedLink, render_html, render_html_with};
use crate::parse;

fn render(source: &str) -> String {
    render_html(&parse(source))
}

#[test]
fn empty_source_renders_nothing() {
    assert_eq!(render(""), "");
}

#[test]
fn paragraphs_escape_text() {
    assert_eq!(
        render("a < b & \"c\" 'd'"),
        "<p>a &lt; b &amp; &quot;c&quot; 'd'</p>\n"
    );
}

#[test]
fn inline_marks_render_their_elements() {
    assert_eq!(
        render("*em* **st** ~~s~~ ==m== __u__ _sub_ ^sup^"),
        "<p><em>em</em> <strong>st</strong> <s>s</s> <mark>m</mark> <u>u</u> <sub>sub</sub> <sup>sup</sup></p>\n"
    );
}

#[test]
fn code_is_escaped_inside_code_element() {
    assert_eq!(render("`<x>`"), "<p><code>&lt;x&gt;</code></p>\n");
}

#[test]
fn line_breaks_render_as_br_and_newline() {
    assert_eq!(render("a  \nb"), "<p>a<br>\nb</p>\n");
    assert_eq!(render("a\\\nb"), "<p>a<br>\nb</p>\n");
    assert_eq!(render("a\nb\n"), "<p>a\nb</p>\n");
}

#[test]
fn external_links_get_class_and_text_wrapper() {
    assert_eq!(
        render("[x](https://example.com/a \"标题\")"),
        "<p><a class=\"mdpp-external\" href=\"https://example.com/a\" title=\"标题\"><span class=\"mdpp-external__text\">x</span></a></p>\n"
    );
    assert_eq!(
        render("[x](//cdn.example.com/a)"),
        "<p><a class=\"mdpp-external\" href=\"//cdn.example.com/a\"><span class=\"mdpp-external__text\">x</span></a></p>\n"
    );
}

#[test]
fn non_external_links_have_no_class_or_wrapper() {
    assert_eq!(
        render("[x](/a?b=1&c=2 't')"),
        "<p><a href=\"/a?b=1&amp;c=2\" title=\"t\">x</a></p>\n"
    );
}

#[test]
fn autolinks_render_as_links() {
    assert_eq!(
        render("<https://example.com/a>"),
        "<p><a class=\"mdpp-external\" href=\"https://example.com/a\"><span class=\"mdpp-external__text\">example.com/a</span></a></p>\n"
    );
    assert_eq!(
        render("<user@example.com>"),
        "<p><a href=\"mailto:user@example.com\">user@example.com</a></p>\n"
    );
}

#[test]
fn urls_are_percent_encoded_without_double_encoding() {
    assert_eq!(
        render("[x](中文 路径)"),
        "<p><a href=\"%E4%B8%AD%E6%96%87%20%E8%B7%AF%E5%BE%84\">x</a></p>\n"
    );
    assert_eq!(render("[x](/a%2Fb)"), "<p><a href=\"/a%2Fb\">x</a></p>\n");
}

#[test]
fn images_render_src_alt_and_title() {
    assert_eq!(
        render("![a \"q\"](img.png \"it's\")"),
        "<p><img src=\"img.png\" alt=\"a &quot;q&quot;\" title=\"it&#x27;s\"></p>\n"
    );
}

#[test]
fn wikilinks_render_in_the_missing_form_without_a_resolver() {
    assert_eq!(
        render("[[目标|显示]]"),
        "<p><a class=\"mdpp-wikilink mdpp-wikilink--missing\" data-mdpp-doc=\"目标\" data-mdpp-missing=\"true\">显示</a></p>\n"
    );
}

struct TestResolver;

impl LinkResolver for TestResolver {
    fn resolve(&self, target: &str) -> Option<ResolvedLink> {
        match target {
            "首页" => Some(
                ResolvedLink::link("/page/首页")
                    .attribute("class", "ok")
                    .attribute("data-x", "1"),
            ),
            "node" => Some(ResolvedLink::Node(Box::new(|display| {
                format!("<b>{display}</b>")
            }))),
            _ => None,
        }
    }
}

#[test]
fn wikilinks_use_the_registered_resolver() {
    let context = RenderContext::new().with_links(&TestResolver);
    let tree = parse("[[首页|主页]] [[missing]] [[node|x]]");
    assert_eq!(
        render_html_with(&tree, &context),
        "<p><a class=\"mdpp-wikilink ok\" data-mdpp-doc=\"首页\" href=\"/page/%E9%A6%96%E9%A1%B5\" data-x=\"1\">主页</a> <a class=\"mdpp-wikilink mdpp-wikilink--missing\" data-mdpp-doc=\"missing\" data-mdpp-missing=\"true\">missing</a> <b>x</b></p>\n"
    );
}

#[test]
fn math_renders_with_tex_attribute_and_text() {
    assert_eq!(
        render("$a < b$"),
        "<p><span class=\"mdpp-math mdpp-math--inline\" data-mdpp-tex=\"a &lt; b\">a &lt; b</span></p>\n"
    );
    assert_eq!(
        render("$$ x $$"),
        "<p><span class=\"mdpp-math mdpp-math--display\" data-mdpp-tex=\"x\">x</span></p>\n"
    );
}

#[test]
fn block_errors_render_as_diagnostic_box() {
    assert_eq!(
        render("::missing:"),
        concat!(
            "<div class=\"mdpp-template mdpp-template--unknown\">\n",
            "<p class=\"mdpp-template__head\"><span class=\"mdpp-template__badge\">Unknown block</span><code class=\"mdpp-template__name\">missing</code></p>\n",
            "<p class=\"mdpp-template__why\"></p>\n",
            "<pre><code>::missing:</code></pre>\n",
            "</div>\n",
        )
    );
    let unknown = render("::unknown a=1 b=\"x y\":\n  hidden\n");
    assert!(unknown.contains("mdpp-template--unknown"), "{unknown}");
    assert!(
        unknown.contains("<code class=\"mdpp-template__name\">unknown</code>"),
        "{unknown}"
    );
    assert!(
        unknown.contains("<code class=\"mdpp-template__param\">a=1</code>"),
        "{unknown}"
    );
    assert!(
        unknown.contains("<code class=\"mdpp-template__param\">b=x y</code>"),
        "{unknown}"
    );
    let problem = render("::problem name=example why=bad:\n  hidden\n");
    assert!(problem.contains("mdpp-template--problem"), "{problem}");
    assert!(
        problem.contains("<code class=\"mdpp-template__name\">example</code>"),
        "{problem}"
    );
    assert!(
        problem.contains("<p class=\"mdpp-template__why\">bad</p>"),
        "{problem}"
    );
    assert!(!problem.contains("hidden"), "{problem}");
}

#[test]
fn inline_errors_render_as_inline_span() {
    assert_eq!(
        render("x ::missing[]{body} y"),
        "<p>x <span class=\"mdpp-inline-error\">Inline content problem: missing</span> y</p>\n"
    );
    assert_eq!(
        render("::problem{detail}"),
        "<p><span class=\"mdpp-inline-error\">Inline content problem: detail</span></p>\n"
    );
    assert_eq!(
        render("::x[a"),
        "<p><span class=\"mdpp-inline-error\">Inline content problem: inline call arguments are missing the closing `]`</span></p>\n"
    );
}

#[test]
fn headings_render_levels_and_unique_ids() {
    assert_eq!(
        render("# 标题 一\n\n## 二级 ##\n\n# 标题 一\n\n### A *b*!\n"),
        concat!(
            "<h1 id=\"标题-一\">标题 一</h1>\n",
            "<h2 id=\"二级\">二级</h2>\n",
            "<h1 id=\"标题-一-1\">标题 一</h1>\n",
            "<h3 id=\"a-b\">A <em>b</em>!</h3>\n",
        )
    );
    assert_eq!(
        render("# not-a-tag\n"),
        "<h1 id=\"not-a-tag\">not-a-tag</h1>\n"
    );
    assert_eq!(render("#bad\n"), "<p>#bad</p>\n");
}

#[test]
fn fenced_code_blocks_are_raw_and_strip_the_opening_indent() {
    assert_eq!(
        render("```rust\nfn main() {}\n```\n"),
        "<pre><code class=\"language-rust\">fn main() {}\n</code></pre>\n"
    );
    assert_eq!(
        render("  ```\n  *not em* {{missing}} ::missing:\n  ```\n"),
        "<pre><code>*not em* {{missing}} ::missing:\n</code></pre>\n"
    );
    assert_eq!(
        render("~~~ js extra\nlet x = 1;\n~~~\n"),
        "<pre><code class=\"language-js\">let x = 1;\n</code></pre>\n"
    );
    assert_eq!(
        render("```\nunclosed\n"),
        "<pre><code>unclosed\n</code></pre>\n"
    );
}

#[test]
fn horizontal_rules_render_as_hr() {
    assert_eq!(render("---\n\n***\n\n_ _ _\n"), "<hr>\n<hr>\n<hr>\n");
    assert_eq!(render("--\n"), "<p>--</p>\n");
}

#[test]
fn blockquotes_parse_recursively_and_support_lazy_continuation() {
    assert_eq!(
        render("> 引用\n> 续行\n>\n> 第二段\n"),
        concat!(
            "<blockquote>\n",
            "<p>引用\n续行</p>\n",
            "<p>第二段</p>\n",
            "</blockquote>\n",
        )
    );
    assert_eq!(
        render("> # 标题\n\n> lazy\ncontinued\n"),
        concat!(
            "<blockquote>\n<h1 id=\"标题\">标题</h1>\n</blockquote>\n",
            "<blockquote>\n<p>lazy\ncontinued</p>\n</blockquote>\n",
        )
    );
}

#[test]
fn lists_render_tight_loose_nested_and_ordered_items() {
    assert_eq!(
        render("- a\n- b\n"),
        "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n"
    );
    assert_eq!(
        render("- a\n\n- b\n"),
        concat!(
            "<ul>\n",
            "<li>\n<p>a</p>\n</li>\n",
            "<li>\n<p>b</p>\n</li>\n",
            "</ul>\n",
        )
    );
    assert_eq!(
        render("3. a\n4. b\n"),
        "<ol start=\"3\">\n<li>a</li>\n<li>b</li>\n</ol>\n"
    );
    assert_eq!(
        render("- a\n  - b\n- c\n"),
        concat!(
            "<ul>\n",
            "<li>a\n<ul>\n<li>b</li>\n</ul>\n</li>\n",
            "<li>c</li>\n",
            "</ul>\n",
        )
    );
    assert_eq!(
        render("- item\n  continuation\n"),
        "<ul>\n<li>item\ncontinuation</li>\n</ul>\n"
    );
}

#[test]
fn pipe_tables_render_alignment_cells_and_escaped_pipes() {
    assert_eq!(
        render("| 左 | 中 | 右 |\n| :--- | :---: | ---: |\n| a | b | c |\n| d |\n"),
        concat!(
            "<table>\n<thead>\n<tr>\n",
            "<th style=\"text-align:left\">左</th>\n",
            "<th style=\"text-align:center\">中</th>\n",
            "<th style=\"text-align:right\">右</th>\n",
            "</tr>\n</thead>\n<tbody>\n<tr>\n",
            "<td style=\"text-align:left\">a</td>\n",
            "<td style=\"text-align:center\">b</td>\n",
            "<td style=\"text-align:right\">c</td>\n",
            "</tr>\n<tr>\n",
            "<td style=\"text-align:left\">d</td>\n",
            "<td style=\"text-align:center\"></td>\n",
            "<td style=\"text-align:right\"></td>\n",
            "</tr>\n</tbody>\n</table>\n",
        )
    );
    assert_eq!(
        render("a | b\n--- | ---\nc \\| d | **e**\n"),
        concat!(
            "<table>\n<thead>\n<tr>\n",
            "<th>a</th>\n<th>b</th>\n",
            "</tr>\n</thead>\n<tbody>\n<tr>\n",
            "<td>c | d</td>\n<td><strong>e</strong></td>\n",
            "</tr>\n</tbody>\n</table>\n",
        )
    );
}

#[test]
fn tables_do_not_interrupt_paragraphs() {
    assert_eq!(
        render("para\n| a | b |\n| --- | --- |\n| c | d |\n"),
        "<p>para\n| a | b |\n| --- | --- |\n| c | d |</p>\n"
    );
}

#[test]
fn markdown_blocks_preserve_placeholders_and_embedded_calls() {
    let mut parser = crate::Parser::new();
    parser.define_variable("name", "Orion").unwrap();
    let tree = parser.parse("# Hello {{name}}\n\n- item\n  ::problem why={{name}}:\n");
    let html = crate::render::render_html(&tree);
    assert!(
        html.contains("<h1 id=\"hello-orion\">Hello Orion</h1>"),
        "{html}"
    );
    assert!(html.contains("<li>item"), "{html}");
    assert!(html.contains("Orion"), "{html}");
}

#[test]
fn markdown_blocks_interrupt_paragraphs_according_to_their_rules() {
    assert_eq!(
        render("paragraph\n# heading\n"),
        "<p>paragraph</p>\n<h1 id=\"heading\">heading</h1>\n"
    );
    assert_eq!(
        render("paragraph\n- item\n"),
        "<p>paragraph</p>\n<ul>\n<li>item</li>\n</ul>\n"
    );
    assert_eq!(
        render("paragraph\n2. not a list\n"),
        "<p>paragraph\n2. not a list</p>\n"
    );
    assert_eq!(render("paragraph\n-\n"), "<p>paragraph\n-</p>\n");
}

#[test]
fn heading_slugs_avoid_collisions_and_resource_links_still_work() {
    assert_eq!(
        render("# A\n\n# A\n\n# A-1\n"),
        concat!(
            "<h1 id=\"a\">A</h1>\n",
            "<h1 id=\"a-1\">A</h1>\n",
            "<h1 id=\"a-1-1\">A-1</h1>\n",
        )
    );
    assert_eq!(
        render("# See [[目标|显示]]\n"),
        concat!(
            "<h1 id=\"see-显示\">See ",
            "<a class=\"mdpp-wikilink mdpp-wikilink--missing\" data-mdpp-doc=\"目标\" ",
            "data-mdpp-missing=\"true\">显示</a></h1>\n",
        )
    );
}

#[test]
fn nested_markdown_containers_keep_their_children() {
    assert_eq!(
        render("> > nested\n"),
        "<blockquote>\n<blockquote>\n<p>nested</p>\n</blockquote>\n</blockquote>\n"
    );
    assert_eq!(
        render("- a\n\n  b\n"),
        concat!("<ul>\n", "<li>\n<p>a</p>\n<p>b</p>\n</li>\n", "</ul>\n",)
    );
}

#[test]
fn table_body_rows_stop_at_new_blocks() {
    assert_eq!(
        render("a | b\n--- | ---\nc | d\n# heading\n"),
        concat!(
            "<table>\n<thead>\n<tr>\n<th>a</th>\n<th>b</th>\n",
            "</tr>\n</thead>\n<tbody>\n<tr>\n<td>c</td>\n<td>d</td>\n",
            "</tr>\n</tbody>\n</table>\n",
            "<h1 id=\"heading\">heading</h1>\n",
        )
    );
}

use crate::render::{AssetKind, render as render_report, render_with};

#[test]
fn rendered_collects_resources_outline_features_and_problems() {
    let source = concat!(
        "# Hello\n\n## Sub\n\n",
        "::element data-mdpp-no-outline:\n  ## Hidden\n\n",
        "```rust\nx\n```\n\n",
        "$y$\n\n",
        "::mermaid:\n  graph TD;\n    A-->B;\n\n",
        "::math:\n  x^2\n\n",
        "::css:\n  .a { color: red; }\n\n",
        "::css:\n  .a { color: red; }\n\n",
        "::js:\n  console.log(1)\n\n",
        "::js:\n  console.log(1)\n\n",
        "::missing:\n\n",
        "::problem name=x why=bad:\n",
    );
    let tree = parse(source);
    let rendered = render_report(&tree);

    assert_eq!(rendered.title(), Some("Hello"));
    assert_eq!(
        rendered
            .outline
            .iter()
            .map(|heading| (heading.level, heading.text.as_str()))
            .collect::<Vec<_>>(),
        vec![(1, "Hello"), (2, "Sub")]
    );
    assert_eq!(rendered.styles, vec![".a { color: red; }"]);
    assert_eq!(rendered.scripts.len(), 1);
    assert!(
        rendered.scripts[0].contains("console.log(1)"),
        "{:?}",
        rendered.scripts
    );
    assert!(rendered.scripts[0].contains("data-mdpp-mode=\"inline\""));
    assert_eq!(rendered.assets.len(), 1);
    assert_eq!(rendered.assets[0].kind, AssetKind::Js);
    assert_eq!(rendered.assets[0].content, "console.log(1)");
    assert!(rendered.features.highlight);
    assert!(rendered.features.math);
    assert!(rendered.features.mermaid);
    assert_eq!(rendered.problems.unknown, 1);
    assert_eq!(rendered.problems.misused, 1);
    assert!(!rendered.html.contains("<style>"), "{}", rendered.html);
    assert!(!rendered.html.contains("<script"), "{}", rendered.html);
    let combined = rendered.html_with_styles();
    assert!(combined.starts_with("<style>\n.a { color: red; }\n</style>\n"));
    assert!(combined.ends_with("</script>\n"));
}

#[test]
fn css_and_js_substitute_placeholders_sanitize_and_escape() {
    let html = render_html(&parse(
        "::css color=red:\n  .a { color: {{color}}; content: \"</style><p>x</p>\"; }\n",
    ));
    assert!(
        html.contains(".a { color: red; content: \"<p>x</p>\"; }"),
        "{html}"
    );
    assert_eq!(html.matches("</style>").count(), 1, "{html}");

    let html = render_html(&parse(
        "::js:\n  const a = \"</script>\"; const b = \"</SCRIPT>\";\n",
    ));
    assert!(html.contains("const a = \"<\\/script>\";"), "{html}");
    assert!(html.contains("const b = \"<\\/SCRIPT>\";"), "{html}");
    assert_eq!(
        html.matches("</script>").count(),
        1,
        "only the resource wrapper closes: {html}"
    );

    let empty = render_report(&parse("::css:\n  \n"));
    assert!(empty.styles.is_empty());
    let error = render_html(&parse("::css:\n  a { color: {{missing}}; }\n"));
    assert!(error.contains("mdpp-template--problem"), "{error}");
    assert!(error.contains("missing"), "{error}");
}

#[test]
fn linked_asset_mode_emits_links_and_assets() {
    let context = RenderContext::new().with_asset_prefix("assets");
    let rendered = render_with(&parse("::js:\n  x()\n\n::js:\n  x()\n"), &context);
    assert_eq!(rendered.assets.len(), 1);
    assert_eq!(rendered.scripts.len(), 1);
    assert!(
        rendered.scripts[0].contains("src=\"assets/mdpp-"),
        "{:?}",
        rendered.scripts
    );
    assert!(
        rendered.scripts[0].contains(".js\""),
        "{:?}",
        rendered.scripts
    );
    assert_eq!(
        rendered.assets[0].file_name(),
        rendered.scripts[0]
            .split("src=\"assets/")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap()
    );
}

#[test]
fn variant_scopes_emit_deferred_css_and_js_placeholders() {
    let rendered = render_report(&parse(concat!(
        "::tabs:\n",
        "  [甲]\n",
        "    ::css:\n",
        "      .tab-a { color: red; }\n",
        "    ::js once:\n",
        "      console.log(\"甲\");\n",
        "    甲文\n",
        "  [乙]\n",
        "    乙文\n",
    )));
    assert!(
        rendered.styles.iter().all(|css| !css.contains(".tab-a")),
        "{:?}",
        rendered.styles
    );
    assert!(rendered.scripts.is_empty(), "{:?}", rendered.scripts);
    assert!(
        rendered.html.contains("data-mdpp-asset=\"css\""),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("data-mdpp-group=\"tabs-1\""),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("data-mdpp-value=\"0\""),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("data-mdpp-key=\"tabs-1:0:css:"),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("data-mdpp-asset=\"js\""),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("data-mdpp-once=\"once\""),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains(".tab-a { color: red; }"),
        "{}",
        rendered.html
    );
}

#[test]
fn code_template_renders_hints_folding_and_source_links() {
    let html = render_html(&parse(concat!(
        "::code lang=rust lines=on start=10 highlight=\"10-11, 12\" fold=open ",
        "source=https://example.com/a.rs source-text=源码:\n",
        "  fn main() {}\n",
        "  // 注释\n",
        "  // 三\n",
    )));
    assert!(html.contains("<figure class=\"mdpp-code\">"), "{html}");
    assert!(html.contains("mdpp-code__title\">Code</span>"), "{html}");
    assert!(
        html.contains("href=\"https://example.com/a.rs\" target=\"_blank\" rel=\"noopener noreferrer\">源码</a>"),
        "{html}"
    );
    assert!(
        html.contains("<details class=\"mdpp-code__fold\" open=\"open\"><summary class=\"mdpp-code__summary\"><span class=\"mdpp-code__title\">Code</span><span class=\"mdpp-code__actions\">"),
        "{html}"
    );
    assert!(
        html.contains("mdpp-code__toggle-closed\">Show code</span><span class=\"mdpp-code__toggle-open\">Hide code</span>"),
        "{html}"
    );
    assert!(
        html.contains(
            "<pre class=\"mdpp-template-code\" data-mdpp-lines=\"on\" data-mdpp-line-start=\"10\" data-mdpp-highlight=\"10-11,12\"><code class=\"language-rust\">"
        ),
        "{html}"
    );
    assert!(html.contains("fn main() {}"), "{html}");
    assert!(html.contains("// 三"), "{html}");

    let source_only = render_html(&parse("::code source=https://example.com/a.rs:\n  x\n"));
    assert!(
        source_only.contains("<figcaption class=\"mdpp-code__head\">"),
        "{source_only}"
    );

    let closed = render_html(&parse("::code fold=on:\n  x\n"));
    assert!(
        closed.contains("<details class=\"mdpp-code__fold\">"),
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
        "<pre class=\"mdpp-template-code\"><code>fn main() {}</code></pre>\n"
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
            html.contains("mdpp-template--problem"),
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
        mermaid.contains("<div class=\"mdpp-diagram\">"),
        "{mermaid}"
    );
    assert!(
        mermaid.contains("data-mdpp-source=\"graph TD;\n  A[开始] --&gt; B{行不行}\""),
        "{mermaid}"
    );
    assert!(!mermaid.contains("<b>"), "{mermaid}");
    assert!(render_html(&parse("::mermaid:\n")).contains("no diagram found"));

    let math = render_html(&parse("::math:\n  \\frac{a}{b} = c_1 * d\n"));
    assert!(
        math.contains("class=\"mdpp-math mdpp-math--display\""),
        "{math}"
    );
    assert!(
        math.contains("data-mdpp-tex=\"\\frac{a}{b} = c_1 * d\""),
        "{math}"
    );
    assert!(!math.contains("<em>"), "{math}");
    assert!(render_html(&parse("::math:\n")).contains("no formula found"));

    let demo = render_html(&parse("::demo:\n  **粗** 与 `代码`\n"));
    assert!(
        demo.contains("<pre class=\"mdpp-template-code\"><code class=\"language-html\">&lt;p&gt;&lt;strong&gt;粗&lt;/strong&gt; 与 &lt;code&gt;代码&lt;/code&gt;&lt;/p&gt;</code></pre>"),
        "{demo}"
    );
    assert!(!demo.contains("<strong>粗</strong>"), "{demo}");

    let nested = render_html(&parse("::demo:\n  ::note:\n    框里的话\n"));
    assert!(!nested.contains("<div class=\"mdpp-callout"), "{nested}");
    assert!(
        nested.contains("mdpp-callout mdpp-callout--note"),
        "{nested}"
    );
    assert!(render_html(&parse("::demo:\n")).contains("::demo needs something to demonstrate"));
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

#[test]
fn image_video_and_audio_render_expected_markup() {
    let image = render_html(&parse(
        "::image alt=示意图 width=320 height=200 caption=图注:\n  /img/a.png\n",
    ));
    assert!(
        image.contains("<figure class=\"mdpp-image mdpp-image--center\">"),
        "{image}"
    );
    assert!(
        image.contains("<img src=\"/img/a.png\" alt=\"示意图\" loading=\"lazy\" style=\"max-width: 320px;max-height: 200px;\">"),
        "{image}"
    );
    assert!(image.contains("<figcaption>图注</figcaption>"), "{image}");

    let from_body = render_html(&parse("::image alt=图:\n  /x.svg\n"));
    assert!(from_body.contains("src=\"/x.svg\""), "{from_body}");
    assert!(!from_body.contains("<figcaption>"), "{from_body}");
    let no_alt = render_html(&parse("::image:\n  /x.png\n"));
    assert!(no_alt.contains("alt=\"\""), "{no_alt}");
    let sneaky = render_html(&parse(
        "::image width=\"1px; background: url(//evil)\":\n  /x.svg\n",
    ));
    assert!(!sneaky.contains("style="), "{sneaky}");

    let inline = render_html(&parse("::image mode=inline alt=星标:\n  /i.svg\n"));
    assert!(inline.contains(
        "<img class=\"mdpp-image mdpp-image--inline\" src=\"/i.svg\" alt=\"星标\" loading=\"lazy\">"
    ), "{inline}");
    assert!(!inline.contains("<figure"), "{inline}");
    assert!(!inline.contains("<figcaption"), "{inline}");

    let video = render_html(&parse(
        "::video caption=视频说明 width=480 mode=right:\n  /v.mp4\n",
    ));
    assert!(
        video.contains("<figure class=\"mdpp-media mdpp-media--video mdpp-media--right\">"),
        "{video}"
    );
    assert!(
        video.contains("<video src=\"/v.mp4\" controls=\"controls\" preload=\"metadata\" style=\"max-width: 480px;\">"),
        "{video}"
    );
    assert!(
        video.contains("<figcaption>视频说明</figcaption>"),
        "{video}"
    );
    assert!(!video.contains("</video>"), "{video}");

    let audio = render_html(&parse("::audio caption=声音注释:\n  /a.mp3\n"));
    assert!(
        audio.contains("<figure class=\"mdpp-media mdpp-media--audio mdpp-media--center\">"),
        "{audio}"
    );
    assert!(
        audio.contains("<audio src=\"/a.mp3\" controls=\"controls\" preload=\"metadata\">"),
        "{audio}"
    );
    assert!(
        audio.contains("<figcaption>声音注释</figcaption>"),
        "{audio}"
    );
}

#[test]
fn media_blocks_accept_inline_data_and_base64_sources() {
    let data_uri = render_html(&parse(
        "::image alt=像素:\n  data:image/png;base64,iVBORw0KGgo=\n",
    ));
    assert!(
        data_uri.contains("src=\"data:image/png;base64,iVBORw0KGgo=\""),
        "{data_uri}"
    );

    let raw_base64 = render_html(&parse(
        "::image alt=像素 encoding=base64:\n  iVBORw0KGgo=\n",
    ));
    assert!(
        raw_base64.contains("src=\"data:image/png;base64,iVBORw0KGgo=\""),
        "{raw_base64}"
    );

    let mime_check = render_html(&parse(
        "::image encoding=base64 mime=image/png:\n  iVBORw0KGgo=\n",
    ));
    assert!(
        mime_check.contains("src=\"data:image/png;base64,iVBORw0KGgo=\""),
        "{mime_check}"
    );

    let wrapped = render_html(&parse("::image encoding=base64:\n  iVBORw0K\n  Ggo=\n"));
    assert!(
        wrapped.contains("src=\"data:image/png;base64,iVBORw0KGgo=\""),
        "{wrapped}"
    );

    let video = render_html(&parse(
        "::video:\n  data:video/mp4;base64,AAAAIGZ0eXBpc29t\n",
    ));
    assert!(
        video.contains("src=\"data:video/mp4;base64,AAAAIGZ0eXBpc29t\""),
        "{video}"
    );

    let audio = render_html(&parse("::audio encoding=base64:\n  UklGRgAAAABXQVZF\n"));
    assert!(
        audio.contains("src=\"data:audio/wav;base64,UklGRgAAAABXQVZF\""),
        "{audio}"
    );
}

#[test]
fn media_blocks_reject_bad_inline_sources() {
    for (source, needle) in [
        ("::image:\n", "missing image source"),
        ("::image src=/a.png:\n  /b.png\n", "`src=` was removed"),
        ("::image:\n  javascript:alert(1)\n", "disallowed scheme"),
        ("::image:\n  /a.png\n  /b.png\n", "single-line URL"),
        (
            "::image:\n  data:text/html;base64,QQ==\n",
            "does not support MIME",
        ),
        (
            "::image:\n  data:image/png;base64,/9j/4AAQ\n",
            "does not match",
        ),
        ("::image:\n  data:image/png,iVBORw0KGgo=\n", "base64"),
        (
            "::image encoding=base64 mime=image/jpeg:\n  iVBORw0KGgo=\n",
            "does not match",
        ),
        (
            "::image encoding=base64:\n  data:image/png;base64,iVBORw0KGgo=\n",
            "data URI",
        ),
        ("::image encoding=base64:\n  not-base64!\n", "base64"),
        (
            "::image:\n  <svg xmlns=\"http://www.w3.org/2000/svg\"></svg>\n",
            "::svg",
        ),
        ("::video:\n", "missing video source"),
        (
            "::audio:\n  data:image/png;base64,iVBORw0KGgo=\n",
            "does not support MIME",
        ),
    ] {
        let html = render_html(&parse(source));
        assert!(
            html.contains("mdpp-template--problem"),
            "{source:?}: {html}"
        );
        assert!(html.contains(needle), "{source:?}: {html}");
    }
}

#[test]
fn media_blocks_report_usage_errors() {
    for (source, needle) in [
        (
            "::image mode=wat:\n  /x.png\n",
            "left / center / right / inline",
        ),
        (
            "::image align=right:\n  /x.png\n",
            "align= was replaced by mode=",
        ),
        (
            "::image mode=inline alt=a caption=c:\n  /x.png\n",
            "mode=inline",
        ),
        (
            "::video mode=inline:\n  /x.mp4\n",
            "video and audio do not support mode=inline",
        ),
        ("::audio mode=up:\n  /a.mp3\n", "left / center / right"),
    ] {
        let html = render_html(&parse(source));
        assert!(
            html.contains("mdpp-template--problem"),
            "{source:?}: {html}"
        );
        assert!(html.contains(needle), "{source:?}: {html}");
    }
}

#[test]
fn image_svg_data_uri_is_sanitized_and_reencoded() {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    let raw = r#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" onload="alert(1)"><script>alert(2)</script><path d="M0 0"/></svg>"#;
    let encoded = STANDARD.encode(raw);
    let source = format!("::image alt=图:\n  data:image/svg+xml;charset=utf-8;base64,{encoded}\n");
    let html = render_html(&parse(&source));
    let src = html
        .split("src=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("image src");
    let payload = src
        .strip_prefix("data:image/svg+xml;base64,")
        .expect("canonical svg data uri");
    let sanitized = String::from_utf8(STANDARD.decode(payload).unwrap()).unwrap();
    assert!(sanitized.contains("<path"), "{sanitized}");
    assert!(
        sanitized.contains("xmlns=\"http://www.w3.org/2000/svg\""),
        "{sanitized}"
    );
    assert!(!sanitized.contains("script"), "{sanitized}");
    assert!(!sanitized.contains("alert"), "{sanitized}");
    assert!(!sanitized.contains("onload"), "{sanitized}");
}

#[test]
fn runtime_placeholders_render_browser_binding_markers() {
    let html = render_html(&parse(
        "时间 {{runtime.datetime.utc}} / {{runtime.datetime.local}}，语言 {{runtime.locale}}。\n",
    ));
    assert!(
        html.contains("<time data-orionml-now=\"utc\" data-orionml-format=\"datetime\"></time>"),
        "{html}"
    );
    assert!(
        html.contains("<time data-orionml-now=\"local\" data-orionml-format=\"datetime\"></time>"),
        "{html}"
    );
    assert!(
        html.contains("<span data-orionml-runtime=\"locale\"></span>"),
        "{html}"
    );

    let sole = render_html(&parse("{{?runtime.date.utc}}\n"));
    assert!(
        sole.contains("<p><time data-orionml-now=\"utc\" data-orionml-format=\"date\"></time></p>"),
        "{sole}"
    );
    let initialized = render_html(&parse("{{runtime.initialized.timestamp}}\n"));
    assert!(
        initialized.contains("<span data-orionml-runtime=\"initialized.timestamp\"></span>"),
        "{initialized}"
    );
}

#[test]
fn svg_block_renders_sanitized_inline_svg() {
    let block = render_html(&parse(
        r##"::svg alt="示意图" caption="图注" mode=center width=320:
  <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" onload="alert(1)">
    <script>alert(2)</script>
    <defs><linearGradient id="g"><stop offset="0" stop-color="#fff"/></linearGradient></defs>
    <rect width="10" height="10" fill="url(#g)"/>
    <use href="#g"/>
  </svg>
"##,
    ));
    assert!(
        block.contains("<figure class=\"mdpp-svg mdpp-svg--center\">"),
        "{block}"
    );
    assert!(block.contains("role=\"img\""), "{block}");
    assert!(block.contains("aria-label=\"示意图\""), "{block}");
    assert!(block.contains("viewBox=\"0 0 10 10\""), "{block}");
    assert!(block.contains("style=\"max-width: 320px;\""), "{block}");
    assert!(block.contains("<figcaption>图注</figcaption>"), "{block}");
    assert!(!block.contains("script"), "{block}");
    assert!(!block.contains("alert"), "{block}");
    assert!(!block.contains("onload"), "{block}");
    let id = block
        .split("id=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap();
    assert!(id.starts_with("orionml-svg-"), "{block}");
    assert!(block.contains(&format!("fill=\"url(#{id})\"")), "{block}");
    assert!(block.contains(&format!("href=\"#{id}\"")), "{block}");

    let inline = render_html(&parse(
        "::svg alt=图标 mode=inline:\n  <svg viewBox=\"0 0 24 24\"><path d=\"M0 0\"/></svg>\n",
    ));
    assert!(
        inline.contains("<svg xmlns=\"http://www.w3.org/2000/svg\""),
        "{inline}"
    );
    assert!(
        inline.contains("class=\"mdpp-svg__graphic mdpp-svg--inline\""),
        "{inline}"
    );
    assert!(inline.contains("role=\"img\""), "{inline}");
    assert!(!inline.contains("<figure"), "{inline}");
    assert!(!inline.contains("<figcaption"), "{inline}");

    let decorative = render_html(&parse(
        "::svg mode=inline:\n  <svg viewBox=\"0 0 24 24\"></svg>\n",
    ));
    assert!(decorative.contains("aria-hidden=\"true\""), "{decorative}");
}

#[test]
fn svg_block_reports_usage_and_structure_errors() {
    for (source, needle) in [
        ("::svg:\n", "missing SVG body"),
        (
            "::svg mode=inline caption=图注:\n  <svg></svg>\n",
            "mode=inline",
        ),
        (
            "::svg src=/x.svg:\n  <svg></svg>\n",
            "does not support src=",
        ),
        ("::svg:\n  <div>x</div>\n", "single complete"),
        ("::svg:\n  <svg></svg><svg></svg>\n", "single complete"),
        ("::svg:\n  <!DOCTYPE svg><svg></svg>\n", "DOCTYPE"),
    ] {
        let html = render_html(&parse(source));
        assert!(
            html.contains("mdpp-template--problem"),
            "{source:?}: {html}"
        );
        assert!(html.contains(needle), "{source:?}: {html}");
    }
}

#[test]
fn html_sanitizes_markdown_slots_and_scripts() {
    let rendered = render_report(&parse(concat!(
        "::html:\n",
        "  <div class=\"box\" onclick=\"x()\"><b>粗</b><script>alert(1)</script><markdown>**内嵌**</markdown></div>\n",
    )));
    assert!(rendered.html.contains("<b>粗</b>"), "{}", rendered.html);
    assert!(!rendered.html.contains("onclick"), "{}", rendered.html);
    assert!(!rendered.html.contains("<script"), "{}", rendered.html);
    assert!(
        rendered.html.contains("<strong>内嵌</strong>"),
        "{}",
        rendered.html
    );
    assert!(!rendered.html.contains("<markdown"), "{}", rendered.html);

    let rendered = render_report(&parse(concat!(
        "::html js:\n",
        "  <div onclick=\"y()\">带脚本</div><script>window.z=1</script>\n",
    )));
    assert!(
        rendered
            .html
            .contains("<html><div onclick=\"y()\">带脚本</div></html>"),
        "{}",
        rendered.html
    );
    assert_eq!(rendered.scripts.len(), 1);
    assert!(
        rendered.scripts[0].contains("window.z=1"),
        "{:?}",
        rendered.scripts
    );
    assert!(rendered.scripts[0].contains("data-mdpp-mode=\"inline\""));

    let rendered = render_report(&parse("::js:\n  const s = \"</script>\";\n"));
    assert_eq!(rendered.scripts.len(), 1);
    assert!(
        rendered.scripts[0].contains("<\\/script>"),
        "{:?}",
        rendered.scripts
    );

    let escaped = render_html(&parse(
        "::html:\n  <p data-x=\"1\" id=\"y\" style=\"color:red\">字</p>\n",
    ));
    assert!(escaped.contains("<p>字</p>"), "{escaped}");
    assert!(!escaped.contains("data-x"), "{escaped}");
    assert!(!escaped.contains("style="), "{escaped}");
}

#[test]
fn ignore_heading_wraps_and_hides_headings_from_outline() {
    let rendered = render_report(&parse(
        "::ignore-heading class=toc-skip:\n  ## 临时标题\n\n# 真标题\n",
    ));
    assert!(
        rendered
            .html
            .contains("<div data-mdpp-no-outline=\"\" class=\"toc-skip\">"),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("<h2 id=\"临时标题\">临时标题</h2>"),
        "{}",
        rendered.html
    );
    assert_eq!(rendered.outline.len(), 1);
    assert_eq!(rendered.outline[0].text, "真标题");
}

#[test]
fn html_markdown_slots_share_resources_outline_and_limits() {
    let rendered = render_report(&parse(concat!(
        "::html:\n",
        "  <section>\n",
        "    <markdown>\n",
        "    ## 槽位标题\n\n",
        "    正文 **粗**\n\n",
        "    ::css:\n",
        "      .slot { color: blue; }\n",
        "    </markdown>\n",
        "  </section>\n",
    )));
    assert!(
        rendered.html.contains("<h2>槽位标题</h2>"),
        "{}",
        rendered.html
    );
    assert!(
        rendered.html.contains("<strong>粗</strong>"),
        "{}",
        rendered.html
    );
    assert_eq!(rendered.styles, vec![".slot { color: blue; }"]);
    assert!(
        rendered
            .outline
            .iter()
            .any(|heading| heading.level == 2 && heading.text == "槽位标题"),
        "{:?}",
        rendered.outline
    );

    fn indent(source: &str) -> String {
        source
            .split_inclusive('\n')
            .map(|line| {
                if line.trim().is_empty() {
                    line.to_string()
                } else {
                    format!("  {line}")
                }
            })
            .collect()
    }
    let mut source = "::html:\n  <markdown>\n  内层\n  </markdown>\n".to_string();
    for _ in 1..9 {
        source = format!(
            "::html:\n{}",
            indent(&format!("<markdown>\n{source}</markdown>\n"))
        );
    }
    let rendered = render_report(&parse(&source));
    assert!(rendered.html.contains("stopping here"), "{}", rendered.html);
    assert!(rendered.problems.misused >= 1, "{:?}", rendered.problems);
}
