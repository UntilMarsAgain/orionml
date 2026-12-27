use super::*;

#[test]
fn angle_url_and_email_autolinks() {
    assert_inline(
        "<https://example.com/a?b=1>",
        vec![link(
            "https://example.com/a?b=1",
            None,
            vec![text("example.com/a?b=1")],
        )],
    );
    assert_inline(
        "<user@example.com>",
        vec![link(
            "mailto:user@example.com",
            None,
            vec![text("user@example.com")],
        )],
    );
    assert_inline("<ab:x>", vec![link("ab:x", None, vec![text("ab:x")])]);
}

#[test]
fn invalid_angle_autolinks_stay_text() {
    assert_inline("<div>", vec![text("<div>")]);
    assert_inline("<a:x>", vec![text("<a:x>")]);
    assert_inline("<a b>", vec![text("<a b>")]);
    assert_inline("<user@example>", vec![text("<user@example>")]);
    assert_inline(
        "<user..name@example.com>",
        vec![text("<user..name@example.com>")],
    );
}

#[test]
fn autolink_display_text_is_human_readable() {
    assert_inline(
        "<https://example.com/>",
        vec![link(
            "https://example.com/",
            None,
            vec![text("example.com")],
        )],
    );
    assert_inline(
        "<https://example.com/a/>",
        vec![link(
            "https://example.com/a/",
            None,
            vec![text("example.com/a")],
        )],
    );
    assert_inline(
        "<https://example.com/a?q=1>",
        vec![link(
            "https://example.com/a?q=1",
            None,
            vec![text("example.com/a?q=1")],
        )],
    );
}

// ---- bare URLs -----------------------------------------------------------

#[test]
fn bare_urls_become_links() {
    assert_inline(
        "see https://example.com/x and more",
        vec![
            text("see "),
            link("https://example.com/x", None, vec![text("example.com/x")]),
            text(" and more"),
        ],
    );
    assert_inline(
        "ftp://example.com/f",
        vec![link(
            "ftp://example.com/f",
            None,
            vec![text("ftp://example.com/f")],
        )],
    );
}

#[test]
fn bare_url_trailing_punctuation_is_not_part_of_the_link() {
    assert_inline(
        "go https://example.com/a.",
        vec![
            text("go "),
            link("https://example.com/a", None, vec![text("example.com/a")]),
            text("."),
        ],
    );
    assert_inline(
        "https://example.com/x)",
        vec![
            link("https://example.com/x", None, vec![text("example.com/x")]),
            text(")"),
        ],
    );
}

#[test]
fn bare_url_keeps_balanced_parentheses() {
    let input = "(https://example.com/a(b))";
    let expected = vec![
        text("("),
        link(
            "https://example.com/a(b)",
            None,
            vec![text("example.com/a(b)")],
        ),
        text(")"),
    ];
    assert_inline(input, expected);
}

#[test]
fn bare_url_needs_a_boundary_before_it() {
    assert_inline("xhttps://example.com", vec![text("xhttps://example.com")]);
    assert_inline(
        "中文https://example.com",
        vec![text("中文https://example.com")],
    );
}

#[test]
fn bare_url_keeps_non_ascii_punctuation() {
    let input = "看 https://example.com/路径。";
    let expected = vec![
        text("看 "),
        link(
            "https://example.com/路径。",
            None,
            vec![text("example.com/路径。")],
        ),
    ];
    assert_inline(input, expected);
}

// ---- inline links and images --------------------------------------------

#[test]
fn inline_links_with_titles() {
    assert_inline(
        "[文字](目标 \"标题\")",
        vec![link("目标", Some("标题"), vec![text("文字")])],
    );
    assert_inline(
        "[文字](<带 空格 的目标> '标题')",
        vec![link("带 空格 的目标", Some("标题"), vec![text("文字")])],
    );
    assert_inline(
        "[文字](目标 (标题))",
        vec![link("目标", Some("标题"), vec![text("文字")])],
    );
    assert_inline("[x]()", vec![link("", None, vec![text("x")])]);
}

#[test]
fn link_targets_with_spaces_are_percent_encoded() {
    assert_inline(
        "[本地](相对 路径.md)",
        vec![link("相对%20路径.md", None, vec![text("本地")])],
    );
    assert_inline(
        "[x](图 (1).png)",
        vec![link("图%20(1).png", None, vec![text("x")])],
    );
    assert_inline("[x](a b \"t\")", vec![text("[x](a b \"t\")")]);
}

#[test]
fn link_targets_and_titles_decode_backslash_escapes() {
    assert_inline(
        r#"[x](a\)b "t\"q")"#,
        vec![link("a)b", Some("t\"q"), vec![text("x")])],
    );
}

#[test]
fn link_text_is_parsed_inline_without_links() {
    assert_inline(
        "[a *b*](u)",
        vec![link("u", None, vec![text("a "), em(vec![text("b")])])],
    );
    assert_inline(
        "[outer [inner](u1)](u2)",
        vec![link("u2", None, vec![text("outer [inner](u1)")])],
    );
}

#[test]
fn reference_style_links_parse_as_reference_nodes() {
    assert_inline("[a][b]", vec![link_ref("b", "[b]", false, vec![text("a")])]);
    assert_inline("[a][]", vec![link_ref("a", "[]", false, vec![text("a")])]);
    assert_inline("[a]", vec![link_ref("a", "", false, vec![text("a")])]);
    assert_inline(
        "![alt *em*][img]",
        vec![link_ref(
            "img",
            "[img]",
            true,
            vec![text("alt "), em(vec![text("em")])],
        )],
    );
    assert_inline(
        "![alt][]",
        vec![link_ref("alt", "[]", true, vec![text("alt")])],
    );
}

#[test]
fn images_strip_inline_markup_from_alt() {
    assert_inline(
        "![替代 *文字*](img.png \"标题\")",
        vec![image("img.png", Some("标题"), "替代 文字")],
    );
    assert_inline("![](img.png)", vec![image("img.png", None, "")]);
}

#[test]
fn an_image_may_sit_inside_link_text() {
    assert_inline(
        "[![alt](img)](url)",
        vec![link("url", None, vec![image("img", None, "alt")])],
    );
}

// ---- footnotes -----------------------------------------------------------

#[test]
fn footnote_references_parse_inline() {
    assert_inline("a[^1]b", vec![text("a"), footnote_ref("1"), text("b")]);
    assert_inline("[^Note]", vec![footnote_ref("Note")]);
    assert_inline("x[^a b]y", vec![text("x"), footnote_ref("a b"), text("y")]);
}

#[test]
fn footnote_references_respect_escapes_and_link_context() {
    assert_inline("\\[^1]", vec![text("[^1]")]);
    assert_inline("`[^1]`", vec![code("[^1]")]);
    assert_inline("$[^1]$", vec![math("[^1]", false)]);
    assert_inline("[^]", vec![text("[^]")]);
    assert_inline("[^1", vec![text("[^1")]);
    assert_inline(
        "[outer [^1]](https://example.com)",
        vec![link("https://example.com", None, vec![text("outer [^1]")])],
    );
    assert_inline(
        "[^1](https://example.com)",
        vec![link("https://example.com", None, vec![text("^1")])],
    );
}

// ---- emphasis ------------------------------------------------------------

#[test]
fn wikilink_basics() {
    assert_inline("[[目标]]", vec![wiki("目标", "目标")]);
    assert_inline("[[目标|显示文字]]", vec![wiki("目标", "显示文字")]);
    assert_inline("[[ 目标 | 文本 ]]", vec![wiki(" 目标 ", " 文本 ")]);
    assert_inline("[[*a*|b]]", vec![wiki("*a*", "b")]);
}

#[test]
fn wikilink_edge_cases() {
    assert_inline("[[|只有显示文字]]", vec![text("[[|只有显示文字]]")]);
    assert_inline("[[只有目标|]]", vec![text("[[只有目标|]]")]);
    assert_inline("[[未闭合", vec![text("[[未闭合")]);
    assert_inline("[[a\\|b]]", vec![wiki("a\\", "b")]);
    assert_inline("*[[a]]*", vec![em(vec![wiki("a", "a")])]);
    assert_inline("`[[a]]`", vec![code("[[a]]")]);
}

// ---- line breaks ---------------------------------------------------------
