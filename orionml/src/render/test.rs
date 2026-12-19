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
        render("::error{detail}"),
        "<p><span class=\"mdpp-inline-error\">行内内容有问题：detail</span></p>\n"
    );
    assert_eq!(
        render("::x[a"),
        "<p><span class=\"mdpp-inline-error\">行内内容有问题：inline call arguments are missing the closing `]`</span></p>\n"
    );
}
