use super::*;
use crate::syntax::scope::Value;

/// Shorthand for a valued argument.
fn arg(key: &str, value: &str) -> CallArg {
    CallArg {
        key: key.to_string(),
        value: Some(Value::text(value)),
    }
}

/// Shorthand for a valueless flag argument.
fn flag(key: &str) -> CallArg {
    CallArg {
        key: key.to_string(),
        value: None,
    }
}

/// Shorthand for a header with no arguments.
fn header(name: &str) -> CallHeader {
    CallHeader {
        name: name.to_string(),
        args: Vec::new(),
    }
}

#[test]
fn triple_colon_fences_are_not_call_headers() {
    for line in [
        "::: {.callout-note}",
        ":::{.callout-note}",
        ":::note",
        ":::note:",
        ":::{.callout-note}:",
        "::: {.callout-note}:",
        ": : note:",
    ] {
        assert_eq!(parse_header(line), None, "line: {line}");
    }
}

#[test]
fn parses_a_header_without_arguments() {
    assert_eq!(parse_header("::name:"), Some(header("name")));
}

#[test]
fn parses_a_header_with_arguments() {
    assert_eq!(
        parse_header("::name key1=value1 \"key 2\"=\"value 2\":"),
        Some(CallHeader {
            name: "name".to_string(),
            args: vec![arg("key1", "value1"), arg("key 2", "value 2")],
        })
    );
}

#[test]
fn parses_flags_and_valued_arguments_together() {
    assert_eq!(
        parse_header("::name flag1 flag2=value:"),
        Some(CallHeader {
            name: "name".to_string(),
            args: vec![flag("flag1"), arg("flag2", "value")],
        })
    );
}

#[test]
fn quoted_key_can_be_a_flag() {
    assert_eq!(
        parse_header("::name \"key 2\":"),
        Some(CallHeader {
            name: "name".to_string(),
            args: vec![flag("key 2")],
        })
    );
}

#[test]
fn quoted_empty_value_is_allowed() {
    assert_eq!(
        parse_header("::name key=\"\":"),
        Some(CallHeader {
            name: "name".to_string(),
            args: vec![arg("key", "")],
        })
    );
}

#[test]
fn bare_empty_value_is_rejected() {
    assert_eq!(parse_header("::name key=:"), None);
    assert_eq!(parse_header("::name key= flag:"), None);
}

#[test]
fn quoted_strings_process_the_two_escapes() {
    assert_eq!(
        parse_header(r#"::name key="a\"b\\c":"#),
        Some(CallHeader {
            name: "name".to_string(),
            args: vec![arg("key", r#"a"b\c"#)],
        })
    );
}

#[test]
fn quoted_string_can_end_with_a_backslash() {
    assert_eq!(
        parse_header(r#"::name key="a\\":"#),
        Some(CallHeader {
            name: "name".to_string(),
            args: vec![arg("key", r"a\")],
        })
    );
}

#[test]
fn other_backslash_sequences_are_kept_literally() {
    assert_eq!(
        parse_header(r#"::name key="a\nb":"#),
        Some(CallHeader {
            name: "name".to_string(),
            args: vec![arg("key", r"a\nb")],
        })
    );
}

#[test]
fn quoted_keys_and_values_may_contain_equals_and_colons() {
    assert_eq!(
        parse_header("::name \"k=1 v\"=\"x:y\":"),
        Some(CallHeader {
            name: "name".to_string(),
            args: vec![arg("k=1 v", "x:y")],
        })
    );
}

#[test]
fn bare_values_allow_equals_and_colons() {
    assert_eq!(
        parse_header("::name url=http://example k=a=b:"),
        Some(CallHeader {
            name: "name".to_string(),
            args: vec![arg("url", "http://example"), arg("k", "a=b")],
        })
    );
}

#[test]
fn names_allow_unicode_letters_digits_and_separators() {
    assert_eq!(
        parse_header("::模板:").map(|h| h.name),
        Some("模板".to_string())
    );
    assert_eq!(
        parse_header("::t-1_x:").map(|h| h.name),
        Some("t-1_x".to_string())
    );
    assert_eq!(
        parse_header("::_private:").map(|h| h.name),
        Some("_private".to_string())
    );
    assert_eq!(
        parse_header("::template:note:").map(|h| h.name),
        Some("template:note".to_string())
    );
}

#[test]
fn invalid_names_are_rejected() {
    assert_eq!(parse_header(":::"), None);
    assert_eq!(parse_header(":: name:"), None);
    assert_eq!(parse_header("::1name:"), None);
    assert_eq!(parse_header("::-name:"), None);
}

#[test]
fn indentation_and_trailing_whitespace_are_allowed() {
    assert_eq!(parse_header("  ::name:"), Some(header("name")));
    assert_eq!(parse_header("::name:  \t"), Some(header("name")));
    assert_eq!(
        parse_header("  ::name key=value:  \t"),
        Some(CallHeader {
            name: "name".to_string(),
            args: vec![arg("key", "value")],
        })
    );
}

#[test]
fn arguments_may_be_separated_by_runs_of_whitespace() {
    assert_eq!(
        parse_header("::name  key1=value1\t\tflag1   key2=\"v 2\":"),
        Some(CallHeader {
            name: "name".to_string(),
            args: vec![arg("key1", "value1"), flag("flag1"), arg("key2", "v 2")],
        })
    );
}

#[test]
fn whitespace_before_the_colon_is_rejected() {
    assert_eq!(parse_header("::name :"), None);
    assert_eq!(parse_header("::name key=value :"), None);
}

#[test]
fn header_must_end_with_a_colon() {
    assert_eq!(parse_header("::name"), None);
    assert_eq!(parse_header("::name key=value"), None);
    assert_eq!(parse_header("::name: trailing"), None);
    assert_eq!(parse_header("::name: trailing:"), None);
}

#[test]
fn whitespace_around_equals_is_rejected() {
    assert_eq!(parse_header("::name key =value:"), None);
    assert_eq!(parse_header("::name key= value:"), None);
}

#[test]
fn adjacent_garbage_after_tokens_is_rejected() {
    assert_eq!(parse_header("::name \"key\"value:"), None);
    assert_eq!(parse_header("::name\"key\"=value:"), None);
    assert_eq!(parse_header("::name key=\"value\"x:"), None);
    assert_eq!(parse_header("::name key=value\"x\":"), None);
    assert_eq!(parse_header("::name key=value\"k2\"=v2:"), None);
}

#[test]
fn unterminated_quotes_are_rejected() {
    assert_eq!(parse_header("::name key=\"value:"), None);
    assert_eq!(parse_header("::name \"key=value:"), None);
}

#[test]
fn quoted_empty_key_is_rejected() {
    assert_eq!(parse_header("::name \"\"=value:"), None);
    assert_eq!(parse_header("::name \"\":"), None);
}

#[test]
fn header_argument_values_parse_placeholders_and_escapes() {
    let header = parse_header("::name key={{title}} escaped=\\{{title}}:").expect("header");
    assert_eq!(header.args[0].key, "key");
    assert_eq!(header.args[0].value, Some(Value::reference("title", false)));
    assert_eq!(header.args[1].value, Some(Value::text("{{title}}")));
}
