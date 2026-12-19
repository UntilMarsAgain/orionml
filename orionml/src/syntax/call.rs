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
//! Inline calls use a bracket-and-brace form:
//!
//! ```text
//! ::name[key1=value1 "key 2"="value 2"]{content}
//! ::name[]{content}
//! ::name{a}
//! ::name[]
//! ```
//!
//! A header line is `::`, a template name, zero or more whitespace-separated
//! arguments, and a trailing colon. An argument is a key with an optional
//! `=value` part (a key without `=` is a valueless flag); keys and values
//! may be quoted with `"..."`, in which case they may contain whitespace
//! and use the escapes `\"` and `\\`.
//!
//! An inline call is `::`, a template name, then one or both of an optional
//! `[args]` group and an optional `{body}` group, immediately following the
//! name. Arguments inside `[...]` use exactly the same rules as block header
//! arguments. Braces in the body may nest; `\{` and `\}` stand for literal
//! braces, and other backslashes are kept as-is.

use crate::syntax::scope::{parse_value, Value};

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
    /// (`key=""`) is `Some(Value::Text(String::new()))`. Placeholder
    /// references in values stay as unbound [`Value::Ref`]s until the engine
    /// captures the lexical environment of the node.
    pub value: Option<Value>,
}

impl CallHeader {
    /// Returns the value of the first argument named `key`.
    pub fn arg_value(&self, key: &str) -> Option<&Value> {
        self.args
            .iter()
            .find(|arg| arg.key == key)
            .and_then(|arg| arg.value.as_ref())
    }
}

/// The result of scanning an inline call (`::name[args]{body}`) at the
/// start of some text.
pub(crate) enum InlineCallScan {
    /// The text does not start with an inline call.
    NotCall,
    /// A well-formed inline call was parsed.
    Parsed {
        /// The parsed name and arguments.
        header: CallHeader,
        /// The body source (brace escapes already decoded).
        body: String,
        /// Bytes consumed from the input.
        consumed: usize,
    },
    /// An inline call started here but its syntax is malformed.
    Malformed {
        /// Why the inline call is malformed.
        message: String,
        /// Bytes consumed from the input (the rest of the line).
        consumed: usize,
    },
}

/// Scans an inline call at the start of `input`.
pub(crate) fn scan_inline_call(input: &str, placeholders: bool) -> InlineCallScan {
    let Some(after) = input.strip_prefix("::") else {
        return InlineCallScan::NotCall;
    };
    let Some((name, rest)) = parse_name(after) else {
        return InlineCallScan::NotCall;
    };
    let Some(first) = rest.chars().next() else {
        return InlineCallScan::NotCall;
    };
    if first != '[' && first != '{' {
        return InlineCallScan::NotCall;
    }

    let line_end = input.find('\n').unwrap_or(input.len());
    let mut pos = input.len() - rest.len();
    let mut args = Vec::new();
    let mut body = String::new();

    if input[pos..].starts_with('[') {
        let start = pos;
        let Some((inner, used)) = scan_bracket_group(&input[pos..]) else {
            return InlineCallScan::Malformed {
                message: "inline call arguments are missing the closing `]`".to_string(),
                consumed: line_end.max(start),
            };
        };
        let Some(parsed) = parse_args(inner, placeholders) else {
            return InlineCallScan::Malformed {
                message: "inline call arguments are invalid".to_string(),
                consumed: line_end.max(start + used),
            };
        };
        args = parsed;
        pos += used;
    }

    if input[pos..].starts_with('{') {
        let start = pos;
        let Some((parsed_body, used)) = scan_brace_body(&input[pos..]) else {
            return InlineCallScan::Malformed {
                message: "inline call body is missing the closing `}`".to_string(),
                consumed: line_end.max(start),
            };
        };
        body = parsed_body;
        pos += used;
    }

    InlineCallScan::Parsed {
        header: CallHeader {
            name: name.to_string(),
            args,
        },
        body,
        consumed: pos,
    }
}

/// Scans a `[...]` group (starting at `[`) with nested brackets, quotes and
/// backslash escapes; returns the inner text and consumed bytes.
fn scan_bracket_group(input: &str) -> Option<(&str, usize)> {
    let mut depth = 1usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (offset, ch) in input[1..].char_indices() {
        let index = 1 + offset;
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if let Some(active) = quote {
            if ch == active {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            continue;
        }
        if ch == '[' {
            depth += 1;
        } else if ch == ']' {
            depth -= 1;
            if depth == 0 {
                return Some((&input[1..index], index + 1));
            }
        }
    }
    None
}

/// Scans a `{...}` body (starting at `{`) with nested braces; `\{` and `\}`
/// become literal braces, other backslashes are kept. Returns the decoded
/// body and consumed bytes.
fn scan_brace_body(input: &str) -> Option<(String, usize)> {
    let mut depth = 1usize;
    let mut out = String::new();
    let mut chars = input[1..].char_indices().peekable();
    while let Some((offset, ch)) = chars.next() {
        let index = 1 + offset;
        if ch == '\\' {
            if let Some(&(_, next)) = chars.peek() {
                if next == '{' || next == '}' {
                    out.push(next);
                    chars.next();
                    continue;
                }
            }
            out.push('\\');
            continue;
        }
        match ch {
            '{' => {
                depth += 1;
                out.push('{');
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((out, index + 1));
                }
                out.push('}');
            }
            _ => out.push(ch),
        }
    }
    None
}

/// Parses zero or more whitespace-separated arguments.
fn parse_args(input: &str, placeholders: bool) -> Option<Vec<CallArg>> {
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
    parse_header_with_placeholders(line, true)
}

/// Parses a call block header line, optionally disabling `{{...}}`
/// placeholder recognition in argument values.
pub(crate) fn parse_header_with_placeholders(line: &str, placeholders: bool) -> Option<CallHeader> {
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
    let (name, rest) = parse_name(body)?;
    let name = name.to_string();

    // Arguments are separated from the name by whitespace.
    if !rest.is_empty() && !starts_with_whitespace(rest) {
        return None;
    }
    let args = parse_args(rest, placeholders)?;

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

#[cfg(test)]
mod test;
