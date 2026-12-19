use super::{render_html, render_html_with, LinkResolver, RenderContext, ResolvedLink};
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
            "<div class=\"mdpp-template mdpp-template--problem\">\n",
            "<p class=\"mdpp-template__head\"><span class=\"mdpp-template__badge\">块的用法有问题</span></p>\n",
            "<p class=\"mdpp-template__why\">no expander registered for template `missing`</p>\n",
            "<pre><code>::missing:</code></pre>\n",
            "</div>\n",
        )
    );
}

#[test]
fn inline_errors_render_as_inline_span() {
    assert_eq!(
        render("x ::missing[]{body} y"),
        "<p>x <span class=\"mdpp-inline-error\">行内内容有问题：no expander registered for template `missing`</span> y</p>\n"
    );
    assert_eq!(
        render("::problem{detail}"),
        "<p><span class=\"mdpp-inline-error\">行内内容有问题：detail</span></p>\n"
    );
    assert_eq!(
        render("::x[a"),
        "<p><span class=\"mdpp-inline-error\">行内内容有问题：inline call arguments are missing the closing `]`</span></p>\n"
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
