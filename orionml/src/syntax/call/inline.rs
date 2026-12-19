//! Inline call scanning (`::name[args]{body}`).

use super::args::parse_args;
use super::args::parse_name;
use super::CallHeader;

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
        if ch == '"' {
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
