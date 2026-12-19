//! Call argument tokenizing and parsing.

use super::CallArg;
use crate::syntax::scope::parse_value;

/// Parses zero or more whitespace-separated arguments.
pub(super) fn parse_args(input: &str, placeholders: bool) -> Option<Vec<CallArg>> {
    let mut rest = input;
    let mut args = Vec::new();
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }

        let (arg, next) = parse_arg(rest, placeholders)?;
        args.push(arg);
        rest = next;

        if !rest.is_empty() && !starts_with_whitespace(rest) {
            return None;
        }
    }
    Some(args)
}

/// Whether `s` starts with a whitespace character.
pub(super) fn starts_with_whitespace(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_whitespace)
}

/// Parses a template name from the start of `input`; returns the name and
/// the remaining input.
pub(super) fn parse_name(input: &str) -> Option<(&str, &str)> {
    let mut end = 0;
    for (i, c) in input.char_indices() {
        let allowed = if i == 0 {
            is_name_start(c)
        } else if c == ':' {
            input[i + 1..].chars().next().is_some_and(is_name_continue)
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
/// `_`, `-`, or `:` (used by explicit `template:name` calls).
fn is_name_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || c == ':'
}

/// Parses one argument from the start of `input`; returns the argument and
/// the remaining input.
fn parse_arg(input: &str, placeholders: bool) -> Option<(CallArg, &str)> {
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
        let (raw_value, rest) = if rest.starts_with('"') {
            parse_quoted(rest)?
        } else {
            let (value, rest) = parse_bare_value(rest)?;
            (value.to_string(), rest)
        };
        let value = parse_value(&raw_value, placeholders).ok()?;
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
