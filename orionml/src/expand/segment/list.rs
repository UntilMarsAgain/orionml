//! List marker recognition and nested list parsing.

use super::util::{join_lines, leading_indent_columns, starts_block_like, strip_columns};
use super::{Parser, lines_end_with_open_paragraph, parse_blocks};
use crate::syntax::ast::{Fragment, Node, TaskStatus};

pub(super) struct ListMarker {
    pub(super) ordered: bool,
    /// Bullet character (`-`, `+`, `*`) or ordered delimiter (`.`, `)`).
    pub(super) marker: char,
    pub(super) start: Option<u64>,
    pub(super) indent_cols: usize,
    pub(super) content_indent: usize,
    pub(super) content_start: usize,
}

pub(super) fn parse_list_marker(text: &str) -> Option<ListMarker> {
    let (indent_cols, indent_bytes) = leading_indent_columns(text);
    if indent_cols > 3 {
        return None;
    }
    let rest = &text[indent_bytes..];
    let first = rest.chars().next()?;

    let (ordered, marker, start, marker_width) = if matches!(first, '-' | '+' | '*') {
        (false, first, None, 1usize)
    } else if first.is_ascii_digit() {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if !(1..=9).contains(&digits) {
            return None;
        }
        let delimiter = rest.chars().nth(digits)?;
        if !matches!(delimiter, '.' | ')') {
            return None;
        }
        let number = rest[..digits].parse::<u64>().ok()?;
        (true, delimiter, Some(number), digits + 1)
    } else {
        return None;
    };

    let after_marker = &rest[marker_width..];
    let (content_start_after_marker, content_indent) = if after_marker.is_empty() {
        (0usize, indent_cols + marker_width + 1)
    } else {
        let first_ws = after_marker.chars().next()?;
        if !matches!(first_ws, ' ' | '\t') {
            return None;
        }
        let mut ws_bytes = 0usize;
        let mut ws_cols = 0usize;
        for ch in after_marker.chars() {
            match ch {
                ' ' => {
                    ws_bytes += 1;
                    ws_cols += 1;
                }
                '\t' => {
                    ws_bytes += 1;
                    let col = indent_cols + marker_width + ws_cols;
                    ws_cols += 4 - col % 4;
                }
                _ => break,
            }
        }
        if ws_cols <= 4 {
            (ws_bytes, indent_cols + marker_width + ws_cols)
        } else {
            (first_ws.len_utf8(), indent_cols + marker_width + 1)
        }
    };

    Some(ListMarker {
        ordered,
        marker,
        start,
        indent_cols,
        content_indent,
        content_start: indent_bytes + marker_width + content_start_after_marker,
    })
}

/// Parses a task marker (`[ ]`, `[x]`, `[X]`, or GitLab `[~]`) at the start
/// of list item content. Returns the state and the content after the marker
/// and following horizontal whitespace.
fn parse_task_marker(text: &str) -> Option<(TaskStatus, &str)> {
    let bytes = text.as_bytes();
    if bytes.len() < 3 || bytes[0] != b'[' || bytes[2] != b']' {
        return None;
    }
    let status = match bytes[1] {
        b' ' => TaskStatus::Todo,
        b'x' | b'X' => TaskStatus::Done,
        b'~' => TaskStatus::Inapplicable,
        _ => return None,
    };
    let after = &text[3..];
    if after.is_empty() {
        return Some((status, after));
    }
    if !after.starts_with([' ', '\t']) {
        return None;
    }
    Some((status, after.trim_start_matches([' ', '\t'])))
}

pub(super) fn parse_list(parser: &Parser<'_, '_>, start: usize) -> (Fragment, usize) {
    let first = parse_list_marker(parser.lines[start].text).expect("list marker was checked");
    let ordered = first.ordered;
    let list_marker = first.marker;
    let list_start = first.start;
    let list_indent = first.indent_cols;
    let mut items = Vec::new();
    let mut tight = true;
    let mut j = start;

    while let Some(marker) = parse_list_marker(parser.lines[j].text) {
        if marker.ordered != ordered
            || marker.marker != list_marker
            || marker.indent_cols != list_indent
        {
            break;
        }

        let content_indent = marker.content_indent;
        let first_line = &parser.lines[j].text[marker.content_start..];
        let (task, first_line) = match parse_task_marker(first_line) {
            Some((status, rest)) => (Some(status), rest),
            None => (None, first_line),
        };
        let mut item_lines: Vec<(String, bool)> =
            vec![(first_line.to_string(), parser.lines[j].has_newline())];
        let mut k = j + 1;
        let mut pending_blanks = 0usize;
        let mut item_saw_blank = false;
        let mut blank_between_items = false;

        while k < parser.lines.len() {
            let line = &parser.lines[k];
            if line.text.trim().is_empty() {
                pending_blanks += 1;
                k += 1;
                continue;
            }

            let (indent_cols, _) = leading_indent_columns(line.text);
            if indent_cols >= content_indent {
                if pending_blanks > 0 {
                    for _ in 0..pending_blanks {
                        item_lines.push((String::new(), true));
                    }
                    pending_blanks = 0;
                    item_saw_blank = true;
                }
                let stripped = strip_columns(line.text, content_indent);
                item_lines.push((stripped.to_string(), line.has_newline()));
                k += 1;
                continue;
            }

            if let Some(next_marker) = parse_list_marker(line.text)
                && next_marker.ordered == ordered
                && next_marker.marker == list_marker
                && next_marker.indent_cols == list_indent
            {
                if pending_blanks > 0 {
                    blank_between_items = true;
                }
                break;
            }

            if pending_blanks > 0 {
                break;
            }

            if !starts_block_like(line.text, parser.placeholders)
                && lines_end_with_open_paragraph(&item_lines, parser.placeholders, parser.scope)
            {
                // Lazy paragraph continuation inside the item.
                item_lines.push((line.text.to_string(), line.has_newline()));
                k += 1;
                continue;
            }
            break;
        }

        while matches!(item_lines.last(), Some((text, _)) if text.trim().is_empty()) {
            item_lines.pop();
        }
        let source = join_lines(&item_lines);
        let children = parse_blocks(&source, parser.placeholders, parser.scope);
        items.push(Fragment::new(Node::ListItem { task }, children));
        if item_saw_blank {
            tight = false;
        }

        j = k;
        if j >= parser.lines.len() {
            break;
        }
        let Some(next_marker) = parse_list_marker(parser.lines[j].text) else {
            break;
        };
        if next_marker.ordered != ordered
            || next_marker.marker != list_marker
            || next_marker.indent_cols != list_indent
        {
            break;
        }
        if blank_between_items {
            tight = false;
        }
    }

    (
        Fragment::new(
            Node::List {
                ordered,
                start: if ordered { list_start } else { None },
                tight,
            },
            items,
        ),
        j,
    )
}
