use super::*;

#[test]
fn footnotes_render_by_first_reference_order_with_backrefs() {
    let html = render(concat!(
        "正文[^b]和[^a]，再次[^b]。\n\n",
        "[^a]: 甲\n",
        "[^b]: 乙\n",
    ));
    assert_eq!(
        html,
        concat!(
            "<p>正文<sup class=\"orionml-footnote-ref\"><a href=\"#fn-1\" id=\"fnref-1\" role=\"doc-noteref\">[1]</a></sup>",
            "和<sup class=\"orionml-footnote-ref\"><a href=\"#fn-2\" id=\"fnref-2\" role=\"doc-noteref\">[2]</a></sup>",
            "，再次<sup class=\"orionml-footnote-ref\"><a href=\"#fn-1\" id=\"fnref-1-2\" role=\"doc-noteref\">[1]</a></sup>。</p>\n",
            "<section class=\"orionml-footnotes\" role=\"doc-endnotes\">\n",
            "<hr>\n",
            "<ol>\n",
            "<li id=\"fn-1\"><p><a class=\"orionml-footnote-backref\" href=\"#fnref-1\" role=\"doc-backlink\" aria-label=\"Back to reference 1\">↑1</a> ",
            "<a class=\"orionml-footnote-backref\" href=\"#fnref-1-2\" role=\"doc-backlink\" aria-label=\"Back to reference 2\">↑2</a> 乙</p>\n</li>\n",
            "<li id=\"fn-2\"><p><a class=\"orionml-footnote-backref\" href=\"#fnref-2\" role=\"doc-backlink\" aria-label=\"Back to reference\">↑</a> 甲</p>\n</li>\n",
            "</ol>\n",
            "</section>\n",
        )
    );
}

#[test]
fn footnote_definitions_support_nested_blocks_and_multiple_paragraphs() {
    let html = render(concat!(
        "引用[^1]。\n\n",
        "[^1]: 第一段\n    续行。\n\n",
        "    第二段。\n\n",
        "    - 项目一\n    - 项目二\n\n",
        "    ```rust\n    fn main() {}\n    ```\n",
    ));
    assert!(
        html.contains(
            "<a class=\"orionml-footnote-backref\" href=\"#fnref-1\" role=\"doc-backlink\" aria-label=\"Back to reference\">↑</a> 第一段\n续行。</p>"
        ),
        "{html}"
    );
    assert!(html.contains("<p>第二段。</p>"), "{html}");
    assert!(
        html.contains("<ul>\n<li>项目一</li>\n<li>项目二</li>\n</ul>"),
        "{html}"
    );
    assert!(
        html.contains("<pre><code class=\"language-rust\">fn main() {}\n</code></pre>"),
        "{html}"
    );
    assert!(
        html.contains("<a class=\"orionml-footnote-backref\" href=\"#fnref-1\""),
        "{html}"
    );
    assert!(!html.contains("[^1]:"), "{html}");
}

#[test]
fn footnote_labels_are_normalized_and_duplicates_use_the_first_definition() {
    let html = render(concat!(
        "一[^Note]二[^a  b]。\n\n",
        "[^ note ]: 第一个\n",
        "[^Note]: 重复定义\n\n",
        "[^A B]: 空白折叠\n",
    ));
    assert!(html.contains(">[1]</a></sup>"), "{html}");
    assert!(html.contains(">[2]</a></sup>"), "{html}");
    assert!(html.contains("第一个"), "{html}");
    assert!(!html.contains("重复定义"), "{html}");
    assert!(html.contains("空白折叠"), "{html}");
}

#[test]
fn unreferenced_definitions_are_omitted_and_missing_references_stay_literal() {
    assert_eq!(render("[^missing]"), "<p>[^missing]</p>\n");
    assert_eq!(render("[^<x>]"), "<p>[^&lt;x&gt;]</p>\n");
    assert_eq!(render("[^unused]: 不显示\n\n正文。\n"), "<p>正文。</p>\n");
    assert_eq!(
        render("\\[^1] `[^1]` $[^1]$\n\n[^1]: 定义\n"),
        "<p>[^1] <code>[^1]</code> <span class=\"orionml-math orionml-math--inline\" data-orionml-tex=\"[^1]\">[^1]</span></p>\n"
    );
}

#[test]
fn footnote_references_are_disabled_in_link_text() {
    let html = render(concat!(
        "[外层 [^1]](https://example.com)\n\n",
        "[^1]: 不会渲染\n",
    ));
    assert!(
        html.contains("<span class=\"orionml-external__text\">外层 [^1]</span>"),
        "{html}"
    );
    assert!(!html.contains("orionml-footnote"), "{html}");
}

#[test]
fn footnote_definitions_inside_containers_are_collected_globally() {
    let html = render(concat!(
        "> 引用内定义。\n",
        ">\n",
        "> [^q]: 引用里的脚注\n\n",
        "- 列表内定义。\n",
        "  [^l]: 列表里的脚注\n\n",
        "正文[^q][^l]。\n",
    ));
    assert!(html.contains("引用里的脚注"), "{html}");
    assert!(html.contains("列表里的脚注"), "{html}");
    assert!(!html.contains("[^q]:"), "{html}");
    assert!(!html.contains("[^l]:"), "{html}");
    assert_eq!(html.matches("orionml-footnote-ref").count(), 2, "{html}");
}

#[test]
fn footnotes_in_nested_markdown_slots_use_a_namespaced_section() {
    let html = render(concat!(
        "外层[^1]。\n\n",
        "[^1]: outer\n\n",
        "::html:\n  <div><markdown>内层[^1]\n\n  [^1]: inner</markdown></div>\n",
    ));
    assert!(html.contains("id=\"fn-1\""), "{html}");
    assert!(html.contains("id=\"fn-e1-1\""), "{html}");
    assert!(html.contains("outer"), "{html}");
    assert!(html.contains("inner"), "{html}");
}

#[test]
fn footnote_headings_do_not_enter_the_document_outline() {
    let rendered = render_report(&parse(concat!(
        "# 正文\n\n",
        "引用[^1]。\n\n",
        "[^1]: 脚注\n\n",
        "    ## 脚注标题\n",
    )));
    assert_eq!(
        rendered
            .outline
            .iter()
            .map(|heading| heading.text.as_str())
            .collect::<Vec<_>>(),
        vec!["正文"]
    );
    assert!(
        rendered.html.contains("<h2 id=\"脚注标题\">脚注标题</h2>"),
        "{}",
        rendered.html
    );
}

#[test]
fn footnote_references_work_inside_templates_and_footnote_bodies() {
    let html = render(concat!(
        "::callout type=note:\n  模板内引用[^a]\n\n",
        "[^a]: 脚注内引用[^b]\n\n",
        "[^b]: 第二个\n",
    ));
    assert!(html.contains("orionml-callout--note"), "{html}");
    assert!(html.contains("href=\"#fn-1\""), "{html}");
    assert!(html.contains("href=\"#fn-2\""), "{html}");
    assert!(html.contains("脚注内引用"), "{html}");
    assert!(html.contains("第二个"), "{html}");
    assert_eq!(html.matches("<li id=\"fn-").count(), 2, "{html}");
}

#[test]
fn footnotes_block_controls_section_position() {
    let html = render(concat!(
        "正文[^1]。\n\n",
        "::footnotes:\n\n",
        "后续内容[^2]。\n\n",
        "[^1]: 第一条\n",
        "[^2]: 第二条\n",
    ));
    let section_pos = html.find("<section class=\"orionml-footnotes\"").unwrap();
    let later_pos = html.find("<p>后续内容").unwrap();
    assert!(section_pos < later_pos, "{html}");
    assert!(html.contains("第一条"), "{html}");
    assert!(html.contains("第二条"), "{html}");
    assert_eq!(
        html.matches("<section class=\"orionml-footnotes\"").count(),
        1,
        "{html}"
    );
    assert!(!html.contains("footnotes-placeholder"), "{html}");
}

#[test]
fn multiple_footnotes_blocks_only_place_the_section_once() {
    let html = render(concat!(
        "::footnotes:\n\n",
        "引用[^1]。\n\n",
        "::footnotes:\n\n",
        "[^1]: 内容\n",
    ));
    assert_eq!(
        html.matches("<section class=\"orionml-footnotes\"").count(),
        1,
        "{html}"
    );
    assert!(
        html.find("<section class=\"orionml-footnotes\"").unwrap() < html.find("<p>引用").unwrap(),
        "{html}"
    );
    assert!(!html.contains("footnotes-placeholder"), "{html}");
}

#[test]
fn footnotes_block_without_references_renders_nothing() {
    let html = render("before\n\n::footnotes:\n\nafter\n");
    assert!(!html.contains("orionml-footnotes"), "{html}");
    assert!(!html.contains("footnotes-placeholder"), "{html}");
    assert_eq!(html, "<p>before</p>\n<p>after</p>\n");
}

#[test]
fn footnotes_block_validates_arguments_and_body() {
    for source in ["::footnotes x=1:\n", "::footnotes:\n  body\n"] {
        let html = render(source);
        assert!(
            html.contains("orionml-template--problem"),
            "{source}: {html}"
        );
    }
    let inline = render("x ::footnotes[]{} y");
    assert!(inline.contains("orionml-inline-error"), "{inline}");
}

#[test]
fn footnote_content_is_rendered_through_normal_safety_rules() {
    let html = render(concat!(
        "引用[^1]。\n\n",
        "[^1]: **加粗** [危险](javascript:alert(1)) <script>x</script>\n",
    ));
    assert!(html.contains("<strong>加粗</strong>"), "{html}");
    assert!(html.contains("<a>危险</a>"), "{html}");
    assert!(!html.contains("javascript:"), "{html}");
    assert!(!html.contains("<script>"), "{html}");
}
