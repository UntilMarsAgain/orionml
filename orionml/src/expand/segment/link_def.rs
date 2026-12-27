//! Link reference definition block parsing (`[label]: destination "title"`).

use super::Parser;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::footnote::normalize_label;
use crate::syntax::inline::parse_definition_tail;

struct DefinitionHeader {
    label: String,
    tail_start: usize,
}

fn parse_header(text: &str) -> Option<DefinitionHeader> {
    let (indent_cols, indent_bytes) = super::util::leading_indent_columns(text);
    if indent_cols > 3 {
        return None;
    }
    let rest = &text[indent_bytes..];
    let body = rest.strip_prefix('[')?;
    if body.starts_with('^') {
        return None;
    }
    let close = body.find(']')?;
    let raw_label = &body[..close];
    if raw_label.contains('[') || raw_label.contains('\n') || raw_label.contains('\r') {
        return None;
    }
    let after_close = &body[close + 1..];
    after_close.strip_prefix(':')?;
    let label = normalize_label(raw_label)?;
    let tail_start = indent_bytes + 1 + close + 1 + 1;
    Some(DefinitionHeader { label, tail_start })
}

/// Whether `text` starts a link reference definition line.
pub(super) fn is_link_definition(text: &str) -> bool {
    let Some(header) = parse_header(text) else {
        return false;
    };
    parse_definition_tail(&text[header.tail_start..]).is_some()
}

/// Parses a one-line link reference definition at `start`.
pub(super) fn parse_link_definition(
    parser: &Parser<'_, '_>,
    start: usize,
) -> Option<(Fragment, usize)> {
    let line = parser.lines.get(start)?;
    let header = parse_header(line.text)?;
    let (target, title) = parse_definition_tail(&line.text[header.tail_start..])?;
    Some((
        Fragment::leaf(Node::LinkDefinition {
            label: header.label,
            target,
            title,
        }),
        start + 1,
    ))
}
