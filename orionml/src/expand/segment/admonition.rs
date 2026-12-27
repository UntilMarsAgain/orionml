//! Material / Python-Markdown admonition syntax (`!!! type`, `??? type`).

use super::Parser;
use super::alert;
use super::util::{join_lines, leading_indent_columns, strip_columns};
use crate::syntax::ast::{BlockKind, ExpansionShape, Fragment, Node};
use crate::syntax::call::{CallArg, CallHeader};
use crate::syntax::scope::Value;

pub(super) struct AdmonitionHeader {
    ty: String,
    title: Option<String>,
    collapsible: Option<&'static str>,
    class: Option<&'static str>,
    indent_cols: usize,
}

fn strip_keyword<'a>(input: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = input.strip_prefix(keyword)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest)
    } else {
        None
    }
}

fn parse_quoted_title(input: &str) -> Option<(String, &str)> {
    let quote = input.chars().next()?;
    if !matches!(quote, '"' | '\'') {
        return None;
    }
    let mut out = String::new();
    let mut i = quote.len_utf8();
    while i < input.len() {
        let ch = input[i..].chars().next()?;
        if ch == '\n' || ch == '\r' {
            return None;
        }
        if ch == '\\' {
            let rest = &input[i + 1..];
            if let Some(next) = rest.chars().next()
                && matches!(next, '"' | '\'' | '\\')
            {
                out.push(next);
                i += 1 + next.len_utf8();
                continue;
            }
            out.push('\\');
            i += 1;
            continue;
        }
        if ch == quote {
            return Some((out, &input[i + ch.len_utf8()..]));
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    None
}

fn parse_header(text: &str) -> Option<AdmonitionHeader> {
    let (indent_cols, indent_bytes) = leading_indent_columns(text);
    if indent_cols > 3 {
        return None;
    }
    let rest = &text[indent_bytes..];
    let (collapsible, after_marker) = if let Some(after) = rest.strip_prefix("!!!") {
        (None, after)
    } else {
        let after = rest.strip_prefix("???")?;
        if let Some(after) = after.strip_prefix('+') {
            (Some("on"), after)
        } else {
            (Some("closed"), after)
        }
    };
    if after_marker.is_empty() || !after_marker.starts_with(char::is_whitespace) {
        return None;
    }
    let mut remaining = after_marker.trim_start();
    let type_end = remaining
        .find(char::is_whitespace)
        .unwrap_or(remaining.len());
    let raw_type = &remaining[..type_end];
    if raw_type.is_empty()
        || !raw_type
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
    {
        return None;
    }
    let ty = raw_type.to_ascii_lowercase();
    if !alert::is_known_type(&ty) {
        return None;
    }
    remaining = remaining[type_end..].trim_start();

    let mut class = None;
    if let Some(after_inline) = strip_keyword(remaining, "inline") {
        let after_inline = after_inline.trim_start();
        if let Some(after_end) = strip_keyword(after_inline, "end") {
            class = Some("orionml-callout--inline-end");
            remaining = after_end.trim_start();
        } else {
            class = Some("orionml-callout--inline");
            remaining = after_inline;
        }
    }

    let title = if remaining.is_empty() {
        None
    } else {
        let (title, rest) = parse_quoted_title(remaining)?;
        if !rest.trim().is_empty() {
            return None;
        }
        Some(title)
    };

    Some(AdmonitionHeader {
        ty,
        title,
        collapsible,
        class,
        indent_cols,
    })
}

/// Whether `text` starts a recognized admonition header.
pub(super) fn is_admonition_start(text: &str) -> bool {
    parse_header(text).is_some()
}

/// Parses a Material/Python-Markdown admonition block.
pub(super) fn parse_admonition(parser: &Parser<'_, '_>, start: usize) -> Option<(Fragment, usize)> {
    let line = parser.lines.get(start)?;
    let header = parse_header(line.text)?;
    debug_assert!(header.indent_cols <= 3);

    let mut inner: Vec<(String, bool)> = Vec::new();
    let mut j = start + 1;
    let mut pending_blanks = 0usize;
    while j < parser.lines.len() {
        let line = &parser.lines[j];
        if line.text.trim().is_empty() {
            pending_blanks += 1;
            j += 1;
            continue;
        }
        let (indent_cols, _) = leading_indent_columns(line.text);
        if indent_cols < 4 {
            break;
        }
        for _ in 0..pending_blanks {
            inner.push((String::new(), true));
        }
        pending_blanks = 0;
        let stripped = strip_columns(line.text, 4);
        inner.push((stripped.to_string(), line.has_newline()));
        j += 1;
    }
    while matches!(inner.last(), Some((text, _)) if text.trim().is_empty()) {
        inner.pop();
    }
    let body = join_lines(&inner);

    let mut args = vec![CallArg {
        key: "type".to_string(),
        value: Some(Value::text(header.ty)),
    }];
    if let Some(title) = header.title {
        args.push(CallArg {
            key: "title".to_string(),
            value: Some(Value::text(title)),
        });
    }
    if let Some(collapsible) = header.collapsible {
        args.push(CallArg {
            key: "collapsible".to_string(),
            value: Some(Value::text(collapsible)),
        });
    }
    if let Some(class) = header.class {
        args.push(CallArg {
            key: "class".to_string(),
            value: Some(Value::text(class)),
        });
    }
    let source = parser.content[parser.lines[start].start..parser.lines[j - 1].end()].to_string();
    Some((
        Fragment::leaf(Node::UnexpandedBlock {
            kind: BlockKind::Invocation {
                header: CallHeader {
                    name: "callout".to_string(),
                    args,
                },
                body,
            },
            content: source,
            expected: ExpansionShape::Block,
        }),
        j,
    ))
}
