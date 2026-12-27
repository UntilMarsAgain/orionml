use super::*;

#[test]
fn reference_links_resolve_full_collapsed_and_shortcut_forms() {
    let html = render(concat!(
        "[完整][repo] [折叠][] [快捷方式]\n\n",
        "[repo]: https://example.com \"标题\"\n",
        "[折叠]: /docs\n",
        "[快捷方式]: /short\n",
    ));
    assert!(
        html.contains(
            "<a class=\"orionml-external\" href=\"https://example.com\" title=\"标题\"><span class=\"orionml-external__text\">完整</span></a>"
        ),
        "{html}"
    );
    assert!(html.contains("<a href=\"/docs\">折叠</a>"), "{html}");
    assert!(html.contains("<a href=\"/short\">快捷方式</a>"), "{html}");
    assert!(!html.contains("[repo]:"), "{html}");
    assert!(!html.contains("[折叠]:"), "{html}");
}

#[test]
fn reference_labels_are_normalized_and_duplicate_definitions_use_the_first() {
    let html = render(concat!(
        "[One][A  B]\n\n",
        "[a b]: /first\n",
        "[A B]: /second\n",
    ));
    assert!(html.contains("href=\"/first\""), "{html}");
    assert!(!html.contains("/second"), "{html}");
}

#[test]
fn reference_images_render_with_stripped_alt_text() {
    let html = render(concat!(
        "![Alt *text*][img] ![second][]\n\n",
        "[img]: img.png \"Title\"\n",
        "[second]: second.png\n",
    ));
    assert!(
        html.contains("<img src=\"img.png\" alt=\"Alt text\" title=\"Title\">"),
        "{html}"
    );
    assert!(
        html.contains("<img src=\"second.png\" alt=\"second\">"),
        "{html}"
    );
}

#[test]
fn unresolved_references_fall_back_to_literal_brackets() {
    assert_eq!(
        render("[foo *bar*][missing] and [plain]"),
        "<p>[foo <em>bar</em>][missing] and [plain]</p>\n"
    );
    assert_eq!(render("![alt][missing]"), "<p>![alt][missing]</p>\n");
}

#[test]
fn reference_definitions_work_inside_containers_and_support_angle_targets() {
    let html = render(concat!(
        "> [quoted]: <https://example.com/a b> 'Quoted title'\n",
        "> text\n\n",
        "See [quoted].\n",
    ));
    assert!(html.contains("https://example.com/a%20b"), "{html}");
    assert!(html.contains("Quoted title"), "{html}");
    assert!(html.contains(">quoted</span>"), "{html}");
}

#[test]
fn reference_links_are_disabled_inside_link_text_and_reject_unsafe_targets() {
    let html = render(concat!(
        "[outer [inner][ref]](https://example.com)\n\n",
        "[ref]: /x\n",
    ));
    assert!(
        html.contains("<span class=\"orionml-external__text\">outer [inner][ref]</span>"),
        "{html}"
    );

    let unsafe_link = render("[bad]\n\n[bad]: javascript:alert(1)\n");
    assert!(!unsafe_link.contains("javascript:"), "{unsafe_link}");
    assert!(unsafe_link.contains("<a>bad</a>"), "{unsafe_link}");
}

#[test]
fn reference_definitions_do_not_interfere_with_footnotes() {
    let html = render("正文[^1]。\n\n[^1]: 脚注内容\n");
    assert!(html.contains("orionml-footnote-ref"), "{html}");
    assert!(html.contains("脚注内容"), "{html}");
    assert!(!html.contains("orionml-template--problem"), "{html}");
}
