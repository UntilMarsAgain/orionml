use super::*;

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
        "<p><a class=\"orionml-external\" href=\"https://example.com/a\" title=\"标题\"><span class=\"orionml-external__text\">x</span></a></p>\n"
    );
    assert_eq!(
        render("[x](//cdn.example.com/a)"),
        "<p><a class=\"orionml-external\" href=\"//cdn.example.com/a\"><span class=\"orionml-external__text\">x</span></a></p>\n"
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
        "<p><a class=\"orionml-external\" href=\"https://example.com/a\"><span class=\"orionml-external__text\">example.com/a</span></a></p>\n"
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
fn unsafe_link_and_image_schemes_are_not_emitted() {
    assert_eq!(
        render("[x](javascript:alert(1))"),
        "<p><a>x</a></p>\n"
    );
    assert_eq!(
        render("[x](data:text/html,x)"),
        "<p><a>x</a></p>\n"
    );
    assert_eq!(
        render("[x](vbscript:msgbox(1))"),
        "<p><a>x</a></p>\n"
    );
    assert_eq!(
        render("![a](javascript:alert(1))"),
        "<p><img alt=\"a\"></p>\n"
    );
    let autolink = render("<javascript:alert(2)>");
    assert!(!autolink.contains("href="), "{autolink}");
    assert!(autolink.contains("javascript:alert(2)"), "{autolink}");
    let obfuscated = render("[x](java\tscript:alert(1))");
    assert!(!obfuscated.contains("href="), "{obfuscated}");
}

#[test]
fn wikilinks_are_disabled_inside_link_text() {
    assert_eq!(
        render("[outer [[inner]]](https://example.com)"),
        "<p><a class=\"orionml-external\" href=\"https://example.com\"><span class=\"orionml-external__text\">outer [[inner]]</span></a></p>\n"
    );
}

#[test]
fn wikilinks_render_in_the_missing_form_without_a_resolver() {
    assert_eq!(
        render("[[目标|显示]]"),
        "<p><a class=\"orionml-wikilink orionml-wikilink--missing\" data-orionml-doc=\"目标\" data-orionml-missing=\"true\">显示</a></p>\n"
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
        "<p><a class=\"orionml-wikilink ok\" data-orionml-doc=\"首页\" href=\"/page/%E9%A6%96%E9%A1%B5\" data-x=\"1\">主页</a> <a class=\"orionml-wikilink orionml-wikilink--missing\" data-orionml-doc=\"missing\" data-orionml-missing=\"true\">missing</a> <b>x</b></p>\n"
    );
}

#[test]
fn math_renders_with_tex_attribute_and_text() {
    assert_eq!(
        render("$a < b$"),
        "<p><span class=\"orionml-math orionml-math--inline\" data-orionml-tex=\"a &lt; b\">a &lt; b</span></p>\n"
    );
    assert_eq!(
        render("$$ x $$"),
        "<p><span class=\"orionml-math orionml-math--display\" data-orionml-tex=\"x\">x</span></p>\n"
    );
}
