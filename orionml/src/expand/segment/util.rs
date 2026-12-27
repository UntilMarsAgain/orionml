//! Shared helpers for the block parser: line splitting, indentation and
//! paragraph-interruption tests.

use super::admonition::is_admonition_start;
use super::footnote::is_footnote_definition;
use super::link_def::is_link_definition;
use super::list::parse_list_marker;
use super::markdown::{is_hr, parse_fence_open, parse_heading, strip_quote_marker};
use crate::syntax::call::parse_header_with_placeholders;

/// A source line together with its raw slice (including a trailing newline,
/// if present) and byte offset in the containing source.
pub(super) struct Line<'a> {
    pub(super) text: &'a str,
    pub(super) raw: &'a str,
    pub(super) start: usize,
}

impl Line<'_> {
    pub(super) fn end(&self) -> usize {
        self.start + self.raw.len()
    }

    pub(super) fn has_newline(&self) -> bool {
        self.raw.ends_with('\n')
    }
}

pub(super) fn split_lines(content: &str) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    let mut offset = 0usize;
    for raw in content.split_inclusive('\n') {
        let text = raw.strip_suffix('\n').unwrap_or(raw);
        lines.push(Line {
            text,
            raw,
            start: offset,
        });
        offset += raw.len();
    }
    lines
}

pub(super) fn leading_indent_columns(text: &str) -> (usize, usize) {
    let mut cols = 0usize;
    let mut bytes = 0usize;
    for ch in text.chars() {
        match ch {
            ' ' => {
                cols += 1;
                bytes += 1;
            }
            '\t' => {
                cols += 4 - cols % 4;
                bytes += 1;
            }
            _ => break,
        }
    }
    (cols, bytes)
}

pub(super) fn strip_columns(text: &str, max_cols: usize) -> &str {
    let mut cols = 0usize;
    let mut bytes = 0usize;
    for ch in text.chars() {
        match ch {
            ' ' if cols < max_cols => {
                cols += 1;
                bytes += 1;
            }
            '\t' if cols < max_cols => {
                let width = 4 - cols % 4;
                if cols + width > max_cols {
                    break;
                }
                cols += width;
                bytes += 1;
            }
            _ => break,
        }
    }
    &text[bytes..]
}

/// The old call-block base indentation rule counts leading whitespace
/// characters (not tab-expanded columns).
pub(super) fn indent_width(text: &str) -> usize {
    text.chars().take_while(|ch| ch.is_whitespace()).count()
}

pub(super) fn interrupts_paragraph(text: &str, placeholders: bool) -> bool {
    parse_header_with_placeholders(text, placeholders).is_some()
        || parse_fence_open(text).is_some()
        || parse_heading(text).is_some()
        || is_hr(text)
        || strip_quote_marker(text).is_some()
        || list_can_interrupt_paragraph(text)
        || is_footnote_definition(text)
        || is_link_definition(text)
        || is_admonition_start(text)
}

pub(super) fn starts_block_like(text: &str, placeholders: bool) -> bool {
    parse_header_with_placeholders(text, placeholders).is_some()
        || parse_fence_open(text).is_some()
        || parse_heading(text).is_some()
        || is_hr(text)
        || strip_quote_marker(text).is_some()
        || parse_list_marker(text).is_some()
        || is_footnote_definition(text)
        || is_link_definition(text)
        || is_admonition_start(text)
}

pub(super) fn list_can_interrupt_paragraph(text: &str) -> bool {
    let Some(marker) = parse_list_marker(text) else {
        return false;
    };
    if marker.ordered && marker.start != Some(1) {
        return false;
    }
    !text[marker.content_start..].trim().is_empty()
}

pub(super) fn join_lines(lines: &[(String, bool)]) -> String {
    let mut out = String::new();
    for (text, has_newline) in lines {
        out.push_str(text);
        if *has_newline {
            out.push('\n');
        }
    }
    out
}
