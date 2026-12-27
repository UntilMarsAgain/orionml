use super::*;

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
    assert_inline(
        ":: x[a]",
        vec![text(":: x"), link_ref("a", "", false, vec![text("a")])],
    );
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
