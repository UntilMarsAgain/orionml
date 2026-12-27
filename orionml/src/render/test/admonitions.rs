use super::*;

#[test]
fn admonitions_lower_to_callouts_with_titles_and_markdown_bodies() {
    let html = render("!!! note\n    这是**提示**。\n");
    assert!(
        html.contains("class=\"orionml-callout orionml-callout--note\""),
        "{html}"
    );
    assert!(
        html.contains("<span class=\"orionml-icon\" data-lucide=\"file-text\" aria-hidden=\"true\"></span>Note"),
        "{html}"
    );
    assert!(html.contains("<strong>提示</strong>"), "{html}");

    let titled = render("!!! warning \"数据删除\"\n    这会删除数据。\n");
    assert!(
        titled.contains("class=\"orionml-callout orionml-callout--warning\""),
        "{titled}"
    );
    assert!(titled.contains("数据删除"), "{titled}");
    assert!(titled.contains("这会删除数据。"), "{titled}");

    let markdown_title = render("!!! info \"**Title**\"\n    body\n");
    assert!(
        markdown_title.contains("<strong>Title</strong>"),
        "{markdown_title}"
    );
}

#[test]
fn admonitions_support_collapsible_and_inline_docking_modifiers() {
    let closed = render("??? tip \"折叠提示\"\n    内容\n");
    assert!(
        closed.contains("<details class=\"orionml-callout__details\">"),
        "{closed}"
    );
    assert!(
        closed.contains("<summary class=\"orionml-callout__title\">"),
        "{closed}"
    );
    assert!(closed.contains("折叠提示"), "{closed}");

    let open = render("???+ warning\n    内容\n");
    assert!(
        open.contains("<details class=\"orionml-callout__details\" open=\"\">"),
        "{open}"
    );

    let left = render("!!! info inline \"左侧\"\n    内容\n");
    assert!(
        left.contains("class=\"orionml-callout orionml-callout--info orionml-callout--inline\""),
        "{left}"
    );
    let right = render("!!! info inline end \"右侧\"\n    内容\n");
    assert!(
        right.contains(
            "class=\"orionml-callout orionml-callout--info orionml-callout--inline-end\""
        ),
        "{right}"
    );
    assert!(right.contains("右侧"), "{right}");
}

#[test]
fn admonition_bodies_support_multi_block_content_and_nested_admonitions() {
    let html = render(concat!(
        "!!! note \"Outer\"\n",
        "    First paragraph.\n",
        "\n",
        "    - item one\n",
        "    - item two\n",
        "\n",
        "    !!! warning \"Inner\"\n",
        "        Inner body.\n",
    ));
    assert!(html.contains("orionml-callout--note"), "{html}");
    assert!(html.contains("<p>First paragraph.</p>"), "{html}");
    assert!(html.contains("<li>item one</li>"), "{html}");
    assert!(html.contains("orionml-callout--warning"), "{html}");
    assert!(html.contains("Inner body."), "{html}");
}

#[test]
fn invalid_or_unknown_admonitions_stay_ordinary_text() {
    let unknown = render("!!! unknown\n    body\n");
    assert!(!unknown.contains("orionml-callout"), "{unknown}");
    assert!(unknown.contains("!!! unknown"), "{unknown}");

    let malformed = render("!!! note trailing\n    body\n");
    assert!(!malformed.contains("orionml-callout"), "{malformed}");
    assert!(malformed.contains("!!! note trailing"), "{malformed}");

    let not_first = render("text !!! note\n    body\n");
    assert!(!not_first.contains("orionml-callout"), "{not_first}");
    assert!(not_first.contains("!!! note"), "{not_first}");
}

#[test]
fn admonitions_work_inside_containers_and_with_footnotes() {
    let html = render(concat!(
        "> !!! note \"Quoted\"\n",
        ">     body\n",
        "\n",
        "!!! tip \"Footnote\"\n",
        "    note[^1]\n",
        "\n",
        "[^1]: footnote text\n",
    ));
    assert!(html.contains("Quoted"), "{html}");
    assert!(html.contains("orionml-callout--tip"), "{html}");
    assert!(html.contains("footnote text"), "{html}");
}
