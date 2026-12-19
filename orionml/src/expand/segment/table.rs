//! GFM pipe-table parsing.

use super::util::{leading_indent_columns, starts_block_like};
use super::Parser;
use crate::syntax::ast::{Fragment, Node, TableAlignment};
use crate::syntax::inline::parse_inline_with_scope;

pub(super) fn parse_table(parser: &Parser<'_, '_>, start: usize) -> Option<(Fragment, usize)> {
    let separator = parser.lines.get(start + 1)?;
    let alignments = parse_table_separator(separator.text)?;
    let header_cells = split_table_row(parser.lines[start].text);
    if header_cells.is_empty() || header_cells.len() != alignments.len() {
        return None;
    }

    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut j = start + 2;
    while j < parser.lines.len() {
        let line = &parser.lines[j];
        if line.text.trim().is_empty() {
            break;
        }
        let (indent_cols, _) = leading_indent_columns(line.text);
        if indent_cols >= 4 {
            break;
        }
        if starts_block_like(line.text, parser.placeholders) {
            break;
        }
        let mut cells = split_table_row(line.text);
        if cells.is_empty() {
            break;
        }
        cells.truncate(alignments.len());
        while cells.len() < alignments.len() {
            cells.push(String::new());
        }
        rows.push(cells);
        j += 1;
    }

    let header_fragments = header_cells
        .iter()
        .enumerate()
        .map(|(index, cell)| table_cell(parser, true, alignments[index], cell))
        .collect();
    let header = Fragment::new(
        Node::TableHead,
        vec![Fragment::new(Node::TableRow, header_fragments)],
    );
    let mut children = vec![header];
    if !rows.is_empty() {
        let body_rows = rows
            .iter()
            .map(|cells| {
                let cell_fragments = cells
                    .iter()
                    .enumerate()
                    .map(|(index, cell)| table_cell(parser, false, alignments[index], cell))
                    .collect();
                Fragment::new(Node::TableRow, cell_fragments)
            })
            .collect();
        children.push(Fragment::new(Node::TableBody, body_rows));
    }

    Some((Fragment::new(Node::Table { alignments }, children), j))
}

fn table_cell(
    parser: &Parser<'_, '_>,
    header: bool,
    align: TableAlignment,
    text: &str,
) -> Fragment {
    let children = parse_inline_with_scope(text, parser.scope, parser.placeholders);
    Fragment::new(
        Node::TableCell {
            header,
            align: Some(align),
        },
        children,
    )
}

/// Splits one pipe-table row into trimmed cell strings.
pub(super) fn split_table_row(input: &str) -> Vec<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut chars = trimmed.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                current.push(ch);
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            '|' => {
                cells.push(std::mem::take(&mut current));
            }
            _ => current.push(ch),
        }
    }
    cells.push(current);

    if trimmed.starts_with('|') && !cells.is_empty() {
        cells.remove(0);
    }
    if ends_with_unescaped_pipe(trimmed) && cells.last().is_some_and(|cell| cell.trim().is_empty())
    {
        cells.pop();
    }
    cells
        .into_iter()
        .map(|cell| cell.trim().to_string())
        .collect()
}

pub(super) fn ends_with_unescaped_pipe(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.last() != Some(&b'|') {
        return false;
    }
    let mut backslashes = 0usize;
    let mut i = bytes.len().saturating_sub(1);
    while i > 0 && bytes[i - 1] == b'\\' {
        backslashes += 1;
        i -= 1;
    }
    backslashes.is_multiple_of(2)
}

pub(super) fn parse_table_separator(line: &str) -> Option<Vec<TableAlignment>> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if !trimmed
        .chars()
        .all(|ch| matches!(ch, '|' | ':' | '-' | ' ' | '\t'))
    {
        return None;
    }
    if !trimmed.contains('|') && !trimmed.contains(':') {
        return None;
    }
    if trimmed.starts_with("- ") || trimmed.starts_with("-\t") {
        return None;
    }

    let cells = split_table_row(line);
    if cells.is_empty() {
        return None;
    }
    let mut alignments = Vec::with_capacity(cells.len());
    for cell in cells {
        let mut body = cell.as_str();
        let left = body.starts_with(':');
        if left {
            body = &body[1..];
        }
        let right = body.ends_with(':');
        if right {
            body = &body[..body.len() - 1];
        }
        if body.is_empty() || !body.chars().all(|ch| ch == '-') {
            return None;
        }
        let alignment = match (left, right) {
            (true, true) => TableAlignment::Center,
            (true, false) => TableAlignment::Left,
            (false, true) => TableAlignment::Right,
            (false, false) => TableAlignment::None,
        };
        alignments.push(alignment);
    }
    Some(alignments)
}
