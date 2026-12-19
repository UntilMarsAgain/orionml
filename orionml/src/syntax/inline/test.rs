use super::{parse_inline, parse_inline_with_scope};
use crate::syntax::ast::{BlockKind, ExpansionShape, Fragment, Node};
use crate::syntax::call::{CallArg, CallHeader};
use crate::syntax::scope::{Scope, Value};

fn text(content: &str) -> Fragment {
    Fragment::leaf(Node::Text {
        content: content.to_string(),
    })
}

fn code(content: &str) -> Fragment {
    Fragment::leaf(Node::Code {
        content: content.to_string(),
    })
}

fn container(node: Node, children: Vec<Fragment>) -> Fragment {
    Fragment::new(node, children)
}

fn em(children: Vec<Fragment>) -> Fragment {
    container(Node::Emphasis, children)
}

fn strong(children: Vec<Fragment>) -> Fragment {
    container(Node::Strong, children)
}

fn strike(children: Vec<Fragment>) -> Fragment {
    container(Node::Strikethrough, children)
}

fn highlight(children: Vec<Fragment>) -> Fragment {
    container(Node::Highlight, children)
}

fn underline(children: Vec<Fragment>) -> Fragment {
    container(Node::Underline, children)
}

fn sub(children: Vec<Fragment>) -> Fragment {
    container(Node::Subscript, children)
}

fn sup(children: Vec<Fragment>) -> Fragment {
    container(Node::Superscript, children)
}

fn link(target: &str, title: Option<&str>, children: Vec<Fragment>) -> Fragment {
    Fragment::new(
        Node::Link {
            target: target.to_string(),
            title: title.map(str::to_string),
        },
        children,
    )
}

fn image(target: &str, title: Option<&str>, alt: &str) -> Fragment {
    Fragment::leaf(Node::Image {
        target: target.to_string(),
        title: title.map(str::to_string),
        alt: alt.to_string(),
    })
}

fn wiki(target: &str, display: &str) -> Fragment {
    Fragment::new(
        Node::WikiLink {
            target: target.to_string(),
        },
        vec![text(display)],
    )
}

fn math(tex: &str, display: bool) -> Fragment {
    Fragment::leaf(Node::Math {
        tex: tex.to_string(),
        display,
    })
}

fn hard_break() -> Fragment {
    Fragment::leaf(Node::HardBreak)
}

fn soft_break() -> Fragment {
    Fragment::leaf(Node::SoftBreak)
}

fn assert_inline(input: &str, expected: Vec<Fragment>) {
    assert_eq!(parse_inline(input), expected, "input: {input:?}");
}

// ---- inline code ---------------------------------------------------------

#[test]
fn inline_code_basics() {
    assert_inline("`code`", vec![code("code")]);
    assert_inline("``a ` b``", vec![code("a ` b")]);
}

#[test]
fn inline_code_folds_newlines_and_trims_one_space() {
    assert_inline("`a\nb`", vec![code("a b")]);
    assert_inline("` a `", vec![code("a")]);
    assert_inline("`  `", vec![code("  ")]);
    assert_inline("` a\nb `", vec![code("a b")]);
}

#[test]
fn unmatched_backticks_stay_text() {
    assert_inline("`a", vec![text("`a")]);
    assert_inline("``a`", vec![text("``a`")]);
}

#[test]
fn inline_code_does_not_parse_markup_inside() {
    assert_inline("`*a* [[x]] $y$`", vec![code("*a* [[x]] $y$")]);
}

// ---- backslash escapes ---------------------------------------------------

#[test]
fn backslash_escapes_ascii_punctuation_only() {
    assert_inline(r"\*not\*", vec![text("*not*")]);
    assert_inline(r"\\", vec![text("\\")]);
    assert_inline(r"\a", vec![text("\\a")]);
    assert_inline(r"\[x](u)", vec![text("[x](u)")]);
    assert_inline(r"\_a\_", vec![text("_a_")]);
}

#[test]
fn backslash_before_newline_is_hard_break() {
    assert_inline("a\\\nb", vec![text("a"), hard_break(), text("b")]);
}

// ---- entities ------------------------------------------------------------

#[test]
fn entities_are_decoded() {
    assert_inline("&amp;", vec![text("&")]);
    assert_inline("&copy;", vec![text("©")]);
    assert_inline("&#123;", vec![text("{")]);
    assert_inline("&#x1F600;", vec![text("😀")]);
    assert_inline("&#X1f600;", vec![text("😀")]);
    assert_inline("&frac12;", vec![text("½")]);
}

#[test]
fn invalid_entities_stay_text() {
    assert_inline("&#xD800;", vec![text("&#xD800;")]);
    assert_inline("&#;", vec![text("&#;")]);
    assert_inline("&amp", vec![text("&amp")]);
    assert_inline("&nope;", vec![text("&nope;")]);
}

#[test]
fn decoded_entities_are_not_reprocessed() {
    assert_inline("&amp;lt;", vec![text("&lt;")]);
    assert_inline("&ast;x&ast;", vec![text("*x*")]);
}

// ---- angle autolinks -----------------------------------------------------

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
fn reference_style_links_are_not_implemented() {
    assert_inline("[a][b]", vec![text("[a][b]")]);
    assert_inline("[a][]", vec![text("[a][]")]);
    assert_inline("[a]", vec![text("[a]")]);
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

// ---- emphasis ------------------------------------------------------------

#[test]
fn star_emphasis_basics() {
    assert_inline("*a*", vec![em(vec![text("a")])]);
    assert_inline("**a**", vec![strong(vec![text("a")])]);
    assert_inline("***a***", vec![em(vec![strong(vec![text("a")])])]);
    assert_inline("a*b*c", vec![text("a"), em(vec![text("b")]), text("c")]);
}

#[test]
fn star_emphasis_nests() {
    assert_inline(
        "**a *b* c**",
        vec![strong(vec![text("a "), em(vec![text("b")]), text(" c")])],
    );
    assert_inline(
        "*a **b** c*",
        vec![em(vec![text("a "), strong(vec![text("b")]), text(" c")])],
    );
    assert_inline(
        "*foo**bar**baz*",
        vec![em(vec![
            text("foo"),
            strong(vec![text("bar")]),
            text("baz"),
        ])],
    );
}

#[test]
fn star_emphasis_edge_cases() {
    assert_inline("**", vec![text("**")]);
    assert_inline("* a*", vec![text("* a*")]);
    assert_inline("*a *", vec![text("*a *")]);
    assert_inline("*a\nb*", vec![em(vec![text("a"), soft_break(), text("b")])]);
    assert_inline(
        "*a `code` b*",
        vec![em(vec![text("a "), code("code"), text(" b")])],
    );
}

#[test]
fn underscores_are_not_emphasis() {
    assert_inline("_a_", vec![sub(vec![text("a")])]);
    assert_inline("__a__", vec![underline(vec![text("a")])]);
}

// ---- strikethrough -------------------------------------------------------

#[test]
fn strikethrough_basics() {
    assert_inline("~~删除~~", vec![strike(vec![text("删除")])]);
    assert_inline("~~*a*~~", vec![strike(vec![em(vec![text("a")])])]);
    assert_inline(
        "~~a ~~b~~ c~~",
        vec![strike(vec![
            text("a "),
            strike(vec![text("b")]),
            text(" c"),
        ])],
    );
}

#[test]
fn strikethrough_triple_and_edge_cases() {
    assert_inline(
        "~~~文字~~~",
        vec![text("~"), strike(vec![text("文字")]), text("~")],
    );
    assert_inline("~~ 贴边 ~~", vec![text("~~ 贴边 ~~")]);
    assert_inline("~~~~", vec![text("~~~~")]);
    assert_inline("~~a", vec![text("~~a")]);
}

// ---- highlight -----------------------------------------------------------

#[test]
fn highlight_basics() {
    assert_inline("==重点==", vec![highlight(vec![text("重点")])]);
    assert_inline(
        "==**加粗**==",
        vec![highlight(vec![strong(vec![text("加粗")])])],
    );
    assert_inline(
        "==a==b==c==",
        vec![
            highlight(vec![text("a")]),
            text("b"),
            highlight(vec![text("c")]),
        ],
    );
}

#[test]
fn escaped_delimiters_and_code_spans_do_not_close_inline_markers() {
    assert_inline("_a\\_b_", vec![sub(vec![text("a_b")])]);
    assert_inline("^a\\^b^", vec![sup(vec![text("a^b")])]);
    assert_inline(
        "==a `==` b==",
        vec![highlight(vec![text("a "), code("=="), text(" b")])],
    );
    assert_inline("==a \\== b==", vec![highlight(vec![text("a == b")])]);
    assert_inline("$a\\$b$", vec![math("a\\$b", false)]);
}

#[test]
fn highlight_triple_and_edge_cases() {
    assert_inline(
        "===a===",
        vec![text("="), highlight(vec![text("a")]), text("=")],
    );
    assert_inline("== a ==", vec![text("== a ==")]);
    assert_inline("==a", vec![text("==a")]);
    assert_inline("x === y", vec![text("x === y")]);
}

// ---- math ----------------------------------------------------------------

#[test]
fn inline_and_display_math() {
    assert_inline("$E=mc^2$", vec![math("E=mc^2", false)]);
    assert_inline("$$a^2 + b^2 = c^2$$", vec![math("a^2 + b^2 = c^2", true)]);
    assert_inline("$$  a  $$", vec![math("a", true)]);
    assert_inline(
        "上 $a\nb$ 下",
        vec![text("上 "), math("a\nb", false), text(" 下")],
    );
}

#[test]
fn math_edge_cases() {
    assert_inline("$ 5 $", vec![text("$ 5 $")]);
    assert_inline("价格 $5 到 $9", vec![text("价格 $5 到 $9")]);
    assert_inline("`$HOME`", vec![code("$HOME")]);
    assert_inline("\\$5", vec![text("$5")]);
}

// ---- underline / subscript / superscript ---------------------------------

#[test]
fn underline_subscript_superscript_basics() {
    assert_inline("__内容__", vec![underline(vec![text("内容")])]);
    assert_inline("_内容_", vec![sub(vec![text("内容")])]);
    assert_inline("^内容^", vec![sup(vec![text("内容")])]);
    assert_inline(
        "H_2_O 与 E=mc^2^ 与 一__重点__二",
        vec![
            text("H"),
            sub(vec![text("2")]),
            text("O 与 E=mc"),
            sup(vec![text("2")]),
            text(" 与 一"),
            underline(vec![text("重点")]),
            text("二"),
        ],
    );
}

#[test]
fn underline_subscript_superscript_rules() {
    assert_inline(
        "__重点_2_注__",
        vec![underline(vec![
            text("重点"),
            sub(vec![text("2")]),
            text("注"),
        ])],
    );
    assert_inline("___a___", vec![text("___a___")]);
    assert_inline("^^^^a^^^^", vec![text("^^^^a^^^^")]);
    assert_inline("_ 5_", vec![text("_ 5_")]);
    assert_inline("^5 ^", vec![text("^5 ^")]);
    assert_inline("_2 3_", vec![text("_2 3_")]);
    assert_inline("^a b^", vec![text("^a b^")]);
    assert_inline(
        "_a_b_c_",
        vec![sub(vec![text("a")]), text("b"), sub(vec![text("c")])],
    );
    assert_inline(
        "__a__b__c__",
        vec![
            underline(vec![text("a")]),
            text("b"),
            underline(vec![text("c")]),
        ],
    );
    assert_inline(
        "__跨\n行__",
        vec![underline(vec![text("跨"), soft_break(), text("行")])],
    );
    assert_inline(r"\^c\^", vec![text("^c^")]);
}

// ---- wiki links ----------------------------------------------------------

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

#[test]
fn soft_and_hard_line_breaks() {
    assert_inline("a  \nb", vec![text("a"), hard_break(), text("b")]);
    assert_inline("a   \nb", vec![text("a"), hard_break(), text("b")]);
    assert_inline("a\\\nb", vec![text("a"), hard_break(), text("b")]);
    assert_inline("a\nb", vec![text("a"), soft_break(), text("b")]);
    assert_inline("a \nb", vec![text("a"), soft_break(), text("b")]);
}

#[test]
fn trailing_spaces_at_paragraph_end_are_dropped() {
    assert_inline("a  ", vec![text("a")]);
}

// ---- raw HTML and unimplemented inline calls -----------------------------

#[test]
fn raw_html_is_disabled_by_default() {
    assert_inline("<span>", vec![text("<span>")]);
    assert_inline("<div>raw</div>", vec![text("<div>raw</div>")]);
    assert_inline("&lt;b&gt;", vec![text("<b>")]);
}

// ---- inline calls --------------------------------------------------------

fn arg(key: &str, value: Option<&str>) -> CallArg {
    CallArg {
        key: key.to_string(),
        value: value.map(Value::text),
    }
}

fn inline_call(name: &str, args: Vec<CallArg>, body: &str) -> Fragment {
    Fragment::leaf(Node::UnexpandedBlock {
        kind: BlockKind::Call(CallHeader {
            name: name.to_string(),
            args,
        }),
        content: body.to_string(),
        expected: ExpansionShape::Inline,
    })
}

fn inline_error(message: &str, content: &str) -> Fragment {
    Fragment::leaf(Node::Error {
        message: Some(message.to_string()),
        content: content.to_string(),
    })
}

#[test]
fn inline_call_forms() {
    assert_inline(
        "::x[a=b]{body}",
        vec![inline_call("x", vec![arg("a", Some("b"))], "body")],
    );
    assert_inline("::x[]{body}", vec![inline_call("x", Vec::new(), "body")]);
    assert_inline("::x{}", vec![inline_call("x", Vec::new(), "")]);
    assert_inline("::x{正文}", vec![inline_call("x", Vec::new(), "正文")]);
    assert_inline(
        "::x[a=b]",
        vec![inline_call("x", vec![arg("a", Some("b"))], "")],
    );
    assert_inline(
        "::x[flag]",
        vec![inline_call("x", vec![arg("flag", None)], "")],
    );
    assert_inline(
        "::name[key1=value1 \"key 2\"=\"value 2\"]{content}",
        vec![inline_call(
            "name",
            vec![arg("key1", Some("value1")), arg("key 2", Some("value 2"))],
            "content",
        )],
    );
}

#[test]
fn inline_call_bare_arguments_may_contain_apostrophes() {
    assert_inline(
        "::x[it's]{body}",
        vec![inline_call("x", vec![arg("it's", None)], "body")],
    );
}

#[test]
fn inline_call_bodies_nest_and_unescape_braces() {
    assert_inline(
        "::x{a {b} c}",
        vec![inline_call("x", Vec::new(), "a {b} c")],
    );
    assert_inline(
        "::x{甲 \\{ 乙 \\}}",
        vec![inline_call("x", Vec::new(), "甲 { 乙 }")],
    );
    assert_inline("::x{a\\nb}", vec![inline_call("x", Vec::new(), "a\\nb")]);
}

#[test]
fn non_calls_stay_text() {
    assert_inline("::x", vec![text("::x")]);
    assert_inline("::x y", vec![text("::x y")]);
    assert_inline(":: x[a]", vec![text(":: x[a]")]);
    assert_inline("::x a=b:", vec![text("::x a=b:")]);
    assert_inline(
        "a ::x[] b",
        vec![text("a "), inline_call("x", Vec::new(), ""), text(" b")],
    );
}

#[test]
fn malformed_inline_calls_become_inline_errors() {
    assert_inline(
        "::x[a",
        vec![inline_error(
            "inline call arguments are missing the closing `]`",
            "::x[a",
        )],
    );
    assert_inline(
        "::x{abc",
        vec![inline_error(
            "inline call body is missing the closing `}`",
            "::x{abc",
        )],
    );
    assert_inline(
        "::x[a=]",
        vec![inline_error("inline call arguments are invalid", "::x[a=]")],
    );
    assert_inline(
        "::x[a\nnext",
        vec![
            inline_error("inline call arguments are missing the closing `]`", "::x[a"),
            soft_break(),
            text("next"),
        ],
    );
}

// ---- placeholders --------------------------------------------------------

fn scope_with(params: Vec<(&str, &str)>) -> std::sync::Arc<Scope> {
    let params = params
        .into_iter()
        .map(|(key, value)| (key.to_string(), Value::text(value)))
        .collect();
    Scope::new(
        "T",
        ExpansionShape::Block,
        params,
        Value::text("body"),
        None,
    )
    .expect("valid scope")
}

#[test]
fn placeholders_use_the_root_scope_outside_templates() {
    assert_inline(
        "{{name}}",
        vec![inline_error(
            "undefined template variable `name`",
            "{{name}}",
        )],
    );
    assert_inline("{{?name}}", vec![]);
    assert_inline("\\{{name}}", vec![text("{{name}}")]);
    assert_inline("`{{name}}`", vec![code("{{name}}")]);
    assert_inline(
        "{{}}",
        vec![inline_error("placeholder name cannot be empty", "{{}}")],
    );
    assert_inline(
        "x {{name",
        vec![
            text("x "),
            inline_error("placeholder is not closed", "{{name"),
        ],
    );
}

#[test]
fn placeholders_resolve_values_against_their_scope() {
    let scope = scope_with(vec![("title", "Hello")]);
    assert_eq!(
        parse_inline_with_scope("x {{title}}", &scope, true),
        vec![text("x Hello")]
    );
    assert_eq!(
        parse_inline_with_scope("**{{title}}**", &scope, true),
        vec![strong(vec![text("Hello")])]
    );
    assert_eq!(
        parse_inline_with_scope("{{body}}", &scope, true),
        vec![text("body")]
    );
}

#[test]
fn placeholder_values_are_parsed_inline_but_not_rescanned() {
    let scope = scope_with(vec![("markup", "*x*"), ("raw", "{{missing}}")]);
    assert_eq!(
        parse_inline_with_scope("{{markup}}", &scope, true),
        vec![em(vec![text("x")])]
    );
    assert_eq!(
        parse_inline_with_scope("{{raw}}", &scope, true),
        vec![text("{{missing}}")]
    );
    assert_eq!(
        parse_inline_with_scope("{{raw}}", &scope, false),
        vec![text("{{raw}}")]
    );
}

#[test]
fn placeholders_do_not_span_lines_and_reject_brace_names() {
    assert_inline(
        "x {{a\nb}} y",
        vec![
            text("x "),
            inline_error("placeholder is not closed", "{{a"),
            soft_break(),
            text("b}} y"),
        ],
    );
    assert_inline(
        "{{a{b}}",
        vec![inline_error(
            "placeholder name cannot contain braces",
            "{{a{b}}",
        )],
    );
}

#[test]
fn inline_placeholder_values_keep_their_own_spacing() {
    let scope = scope_with(vec![("pad", "x ")]);
    assert_eq!(
        parse_inline_with_scope("a {{pad}}b", &scope, true),
        vec![text("a x b")]
    );
}
