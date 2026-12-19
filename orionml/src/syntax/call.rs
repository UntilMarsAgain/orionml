//! Call syntax.
//!
//! Call blocks start with a header line that ends with a colon:
//!
//! ```text
//! ::name key1=value1 "key 2"="value 2":
//!   content
//!
//! ::name:
//!   content
//! ```
//!
//! Inline calls use a bracket-and-brace form (not implemented yet):
//!
//! ```text
//! ::name[key1=value1 "key 2"="value 2"]{content}
//! ::name[]{content}
//! ```
//!
//! A header line is `::`, a template name, zero or more whitespace-separated
//! arguments, and a trailing colon. An argument is a key with an optional
//! `=value` part (a key without `=` is a valueless flag); keys and values
//! may be quoted with `"..."`, in which case they may contain whitespace
//! and use the escapes `\"` and `\\`.

/// A parsed call header line (`::name ...:`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallHeader {
    /// The template name following `::`.
    pub name: String,
    /// The arguments, in source order.
    pub args: Vec<CallArg>,
}

/// One argument of a call: a key with an optional value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallArg {
    /// The argument key.
    pub key: String,
    /// The argument value: `None` for a flag (a key with no `=`), or
    /// `Some(value)` for `key=value`. An explicitly quoted empty value
    /// (`key=""`) is `Some("")`.
    pub value: Option<String>,
}

/// Parses a call block header line (without its line terminator),
/// returning `None` when the line is not a valid header.
///
/// Leading indentation and trailing whitespace after the final colon are
/// allowed. The line must end with `:` with no whitespace before it;
/// anything else makes it a natural line, not a call header.
///
/// # Grammar
///
/// - `::` then a template name: the first character is a (Unicode) letter
///   or `_`, the remaining characters are letters, digits, `_`, or `-`;
/// - zero or more whitespace-separated arguments;
/// - an argument is a key with an optional `=value`. Keys and values are
///   either bare (no whitespace or `"`; bare keys also exclude `=`, and
///   bare values must be non-empty) or double-quoted (possibly empty;
///   `\"` and `\\` are escapes, any other backslash is kept literally);
/// - a final `:` with no whitespace before it.
pub fn parse_header(line: &str) -> Option<CallHeader> {
    // Leading indentation and trailing whitespace (allowed after the final
    // colon) are not part of the header itself.
    let line = line.trim();

    // A header must start with `::` and end with `:`.
    let body = line.strip_prefix("::")?.strip_suffix(':')?;

    // Whitespace before the colon is not allowed (`::name :`).
    if body.chars().last().is_some_and(char::is_whitespace) {
        return None;
    }

    // Template name.
    let (name, mut rest) = parse_name(body)?;
    let name = name.to_string();

    // Arguments are separated from the name and from each other by
    // whitespace.
    if !rest.is_empty() && !starts_with_whitespace(rest) {
        return None;
    }

    let mut args = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }

        let (arg, next) = parse_arg(rest)?;
        args.push(arg);
        rest = next;

        if !rest.is_empty() && !starts_with_whitespace(rest) {
            return None;
        }
    }

    Some(CallHeader { name, args })
}

/// Whether `s` starts with a whitespace character.
fn starts_with_whitespace(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_whitespace)
}

/// Parses a template name from the start of `input`; returns the name and
/// the remaining input.
fn parse_name(input: &str) -> Option<(&str, &str)> {
    let mut end = 0;
    for (i, c) in input.char_indices() {
        let allowed = if i == 0 {
            is_name_start(c)
        } else {
            is_name_continue(c)
        };
        if !allowed {
            break;
        }
        end = i + c.len_utf8();
    }
    if end == 0 {
        return None;
    }
    Some((&input[..end], &input[end..]))
}

/// Whether `c` can start a template name: a (Unicode) letter or `_`.
fn is_name_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

/// Whether `c` can continue a template name: a (Unicode) letter or digit,
/// `_`, or `-`.
fn is_name_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// Parses one argument from the start of `input`; returns the argument and
/// the remaining input.
fn parse_arg(input: &str) -> Option<(CallArg, &str)> {
    let (key, rest) = if input.starts_with('"') {
        parse_quoted(input)?
    } else {
        let (key, rest) = parse_bare_key(input)?;
        (key.to_string(), rest)
    };
    if key.is_empty() {
        // An explicitly quoted empty key is not a valid argument.
        return None;
    }

    if let Some(rest) = rest.strip_prefix('=') {
        let (value, rest) = if rest.starts_with('"') {
            parse_quoted(rest)?
        } else {
            let (value, rest) = parse_bare_value(rest)?;
            (value.to_string(), rest)
        };
        Some((
            CallArg {
                key,
                value: Some(value),
            },
            rest,
        ))
    } else {
        // A key without `=` is a valueless flag.
        Some((CallArg { key, value: None }, rest))
    }
}

/// Parses a bare (unquoted) argument key: a non-empty run of characters
/// other than whitespace, `=`, and `"`.
fn parse_bare_key(input: &str) -> Option<(&str, &str)> {
    let end = input
        .char_indices()
        .find(|&(_, c)| c.is_whitespace() || c == '=' || c == '"')
        .map_or(input.len(), |(i, _)| i);
    if end == 0 {
        return None;
    }
    Some((&input[..end], &input[end..]))
}

/// Parses a bare (unquoted) argument value: a non-empty run of characters
/// other than whitespace and `"` (`=` and `:` are allowed).
fn parse_bare_value(input: &str) -> Option<(&str, &str)> {
    let end = input
        .char_indices()
        .find(|&(_, c)| c.is_whitespace() || c == '"')
        .map_or(input.len(), |(i, _)| i);
    if end == 0 {
        return None;
    }
    Some((&input[..end], &input[end..]))
}

/// Parses a double-quoted string starting at the opening `"`; returns its
/// decoded content and the remaining input.
///
/// Inside the quotes, `\"` and `\\` are escapes; any other backslash is
/// kept literally.
fn parse_quoted(input: &str) -> Option<(String, &str)> {
    let mut rest = input.strip_prefix('"')?;
    let mut out = String::new();

    loop {
        let (c, remaining) = split_first_char(rest)?;
        rest = remaining;

        match c {
            '"' => return Some((out, rest)),
            '\\' => match rest.chars().next() {
                Some('"') => {
                    out.push('"');
                    rest = &rest[1..];
                }
                Some('\\') => {
                    out.push('\\');
                    rest = &rest[1..];
                }
                // Anything else keeps the backslash literally.
                _ => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
}

/// Splits the first character off `input`.
fn split_first_char(input: &str) -> Option<(char, &str)> {
    let c = input.chars().next()?;
    Some((c, &input[c.len_utf8()..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shorthand for a valued argument.
    fn arg(key: &str, value: &str) -> CallArg {
        CallArg {
            key: key.to_string(),
            value: Some(value.to_string()),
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
}
