//! Footnote definition block parsing.

use super::util::{join_lines, leading_indent_columns, strip_columns};
use super::{Parser, parse_blocks};
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::footnote::parse_definition_header;

struct DefinitionHeader {
    label: String,
    content_start: usize,
}

fn parse_header(text: &str) -> Option<DefinitionHeader> {
    let (indent_cols, indent_bytes) = leading_indent_columns(text);
    if indent_cols > 3 {
        return None;
    }
    let rest = &text[indent_bytes..];
    let (label, consumed) = parse_definition_header(rest)?;
    let mut content_start = indent_bytes + consumed;
    let after = &text[content_start..];
    if after.starts_with([' ', '\t']) {
        content_start += 1;
    }
    Some(DefinitionHeader {
        label,
        content_start,
    })
}

/// Whether `text` starts a footnote definition line (`[^label]: ...`).
pub(super) fn is_footnote_definition(text: &str) -> bool {
    parse_header(text).is_some()
}

/// Parses a footnote definition at `start`, including its indented body.
pub(super) fn parse_footnote_definition(
    parser: &Parser<'_, '_>,
    start: usize,
) -> Option<(Fragment, usize)> {
    let line = parser.lines.get(start)?;
    let header = parse_header(line.text)?;
    let mut inner: Vec<(String, bool)> = vec![(
        line.text[header.content_start..].to_string(),
        line.has_newline(),
    )];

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

    let source = join_lines(&inner);
    let children = parse_blocks(&source, parser.placeholders, parser.scope);
    Some((
        Fragment::new(
            Node::FootnoteDefinition {
                label: header.label,
            },
            children,
        ),
        j,
    ))
}
