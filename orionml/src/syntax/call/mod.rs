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

mod args;
mod inline;

pub(crate) use inline::{InlineCallScan, scan_inline_call};

use crate::syntax::scope::Value;
use args::{parse_args, parse_name, starts_with_whitespace};

/// Parses a raw argument list from a template section label or similar
/// source fragment, recognizing placeholders when `placeholders` is true.
pub(crate) fn parse_arg_list(input: &str, placeholders: bool) -> Option<Vec<CallArg>> {
    parse_args(input, placeholders)
}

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

#[cfg(test)]
mod test;
