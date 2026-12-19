//! Document segmentation and Markdown block parsing.
//!
//! The parser turns block-level source text into a sequence of [`Fragment`]s:
//!
//! - call blocks (`::name ...:` with an indented body) are dispatched to the
//!   expansion engine as [`Node::UnexpandedBlock`] with [`BlockKind::Call`];
//! - paragraphs are emitted as natural blocks and expanded by the natural
//!   block expander into inline trees;
//! - Markdown block constructs (headings, fenced code, blockquotes, lists,
//!   horizontal rules and pipe tables) are classified here, recursively
//!   parsing container contents while preserving the current lexical scope
//!   and placeholder-recognition mode.
//!
//! Containers are parsed synchronously into nested fragments: call blocks and
//! paragraphs inside a blockquote or list item stay inside that container, and
//! are queued for expansion together with the rest of their sibling nodes.

use crate::syntax::ast::{BlockKind, ExpansionShape, Fragment, Node, TableAlignment};
use crate::syntax::call::{parse_header_with_placeholders, CallHeader};
use crate::syntax::inline::parse_inline_with_scope;
use crate::syntax::scope::Scope;

/// A source line together with its raw slice (including a trailing newline,
/// if present) and byte offset in the containing source.
struct Line<'a> {
    text: &'a str,
    raw: &'a str,
    start: usize,
}

impl Line<'_> {
    fn end(&self) -> usize {
        self.start + self.raw.len()
    }

    fn has_newline(&self) -> bool {
        self.raw.ends_with('\n')
    }
}

fn split_lines(content: &str) -> Vec<Line<'_>> {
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

/// Parses block-level source text into block fragments.
pub(super) fn parse_blocks(content: &str, placeholders: bool, scope: &Scope) -> Vec<Fragment> {
    let lines = split_lines(content);
    let parser = Parser {
        content,
        lines: &lines,
        placeholders,
        scope,
    };
    parser.parse()
}

/// Compatibility helper for the segmentation tests: returns the top-level
/// payloads produced for a document using an empty root scope.
#[cfg(test)]
pub(super) fn segment(content: &str) -> Vec<Node> {
    let scope = Scope::root();
    parse_blocks(content, true, &scope)
        .into_iter()
        .map(|fragment| fragment.node)
        .collect()
}

struct Parser<'a, 's> {
    content: &'a str,
    lines: &'a [Line<'a>],
    placeholders: bool,
    scope: &'s Scope,
}

impl Parser<'_, '_> {
    fn parse(&self) -> Vec<Fragment> {
        let mut out = Vec::new();
        let mut i = 0usize;

        while i < self.lines.len() {
            if self.lines[i].text.trim().is_empty() {
                i += 1;
                continue;
            }

            if let Some(header) =
                parse_header_with_placeholders(self.lines[i].text, self.placeholders)
            {
                let (fragment, next) = self.collect_call(i, header);
                out.push(fragment);
                i = next;
                continue;
            }

            if let Some((level, title)) = parse_heading(self.lines[i].text) {
                let children = parse_inline_with_scope(&title, self.scope, self.placeholders);
                out.push(Fragment::new(Node::Heading { level }, children));
                i += 1;
                continue;
            }

            if let Some(open) = parse_fence_open(self.lines[i].text) {
                let (fragment, next) = self.collect_fence(i, open);
                out.push(fragment);
                i = next;
                continue;
            }

            if is_hr(self.lines[i].text) {
                out.push(Fragment::leaf(Node::HorizontalRule));
                i += 1;
                continue;
            }

            if strip_quote_marker(self.lines[i].text).is_some() {
                let (fragment, next) = self.collect_quote(i);
                out.push(fragment);
                i = next;
                continue;
            }

            if parse_list_marker(self.lines[i].text).is_some() {
                let (fragment, next) = self.parse_list(i);
                out.push(fragment);
                i = next;
                continue;
            }

            if let Some((fragment, next)) = self.try_parse_table(i) {
                out.push(fragment);
                i = next;
                continue;
            }

            let start = i;
            let mut j = i + 1;
            while j < self.lines.len() {
                let text = self.lines[j].text;
                if text.trim().is_empty() {
                    break;
                }
                if interrupts_paragraph(text, self.placeholders) {
                    break;
                }
                j += 1;
            }
            let content = &self.content[self.lines[start].start..self.lines[j - 1].end()];
            out.push(Fragment::leaf(Node::UnexpandedBlock {
                kind: BlockKind::Natural,
                content: content.to_string(),
                expected: ExpansionShape::Block,
            }));
            i = j;
        }

        out
    }

    fn collect_call(&self, start: usize, header: CallHeader) -> (Fragment, usize) {
        let base = indent_width(self.lines[start].text);
        let mut end = self.lines[start].end();
        let mut j = start + 1;
        while j < self.lines.len() {
            let line = &self.lines[j];
            if line.text.trim().is_empty() {
                j += 1;
                continue;
            }
            if indent_width(line.text) > base {
                end = line.end();
                j += 1;
                continue;
            }
            break;
        }

        let content = self.content[self.lines[start].start..end].to_string();
        (
            Fragment::leaf(Node::UnexpandedBlock {
                kind: BlockKind::Call(header),
                content,
                expected: ExpansionShape::Block,
            }),
            j,
        )
    }

    fn collect_fence(&self, start: usize, open: FenceOpen) -> (Fragment, usize) {
        let mut body = String::new();
        let mut j = start + 1;
        while j < self.lines.len() {
            if is_fence_close(self.lines[j].text, open.marker, open.len) {
                j += 1;
                break;
            }
            let stripped = strip_columns(self.lines[j].text, open.indent_cols);
            body.push_str(stripped);
            if self.lines[j].has_newline() {
                body.push('\n');
            }
            j += 1;
        }

        let language = open
            .info
            .split_whitespace()
            .next()
            .filter(|word| !word.is_empty())
            .map(str::to_string);
        (
            Fragment::leaf(Node::CodeBlock {
                language,
                content: body,
            }),
            j,
        )
    }

    fn collect_quote(&self, start: usize) -> (Fragment, usize) {
        let mut inner: Vec<(String, bool)> = Vec::new();
        let mut j = start;
        while j < self.lines.len() {
            let line = &self.lines[j];
            if let Some(stripped) = strip_quote_marker(line.text) {
                inner.push((stripped, line.has_newline()));
                j += 1;
                continue;
            }
            if line.text.trim().is_empty() {
                break;
            }
            // Lazy continuation: a non-blank line that does not start a new
            // block remains part of the quote's paragraph.
            if j > start && !starts_block_like(line.text, self.placeholders) {
                inner.push((line.text.to_string(), line.has_newline()));
                j += 1;
                continue;
            }
            break;
        }

        let source = join_lines(&inner);
        let children = parse_blocks(&source, self.placeholders, self.scope);
        (Fragment::new(Node::BlockQuote, children), j)
    }

    fn parse_list(&self, start: usize) -> (Fragment, usize) {
        let first = parse_list_marker(self.lines[start].text).expect("list marker was checked");
        let ordered = first.ordered;
        let list_start = first.start;
        let list_indent = first.indent_cols;
        let mut items = Vec::new();
        let mut tight = true;
        let mut j = start;

        while let Some(marker) = parse_list_marker(self.lines[j].text) {
            if marker.ordered != ordered || marker.indent_cols != list_indent {
                break;
            }

            let content_indent = marker.content_indent;
            let mut item_lines: Vec<(String, bool)> = vec![(
                self.lines[j].text[marker.content_start..].to_string(),
                self.lines[j].has_newline(),
            )];
            let mut k = j + 1;
            let mut pending_blanks = 0usize;
            let mut item_saw_blank = false;
            let mut blank_between_items = false;

            while k < self.lines.len() {
                let line = &self.lines[k];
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

                if let Some(next_marker) = parse_list_marker(line.text) {
                    if next_marker.ordered == ordered && next_marker.indent_cols == list_indent {
                        if pending_blanks > 0 {
                            blank_between_items = true;
                        }
                        break;
                    }
                }

                if pending_blanks > 0 {
                    break;
                }

                if !starts_block_like(line.text, self.placeholders) {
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
            let children = parse_blocks(&source, self.placeholders, self.scope);
            items.push(Fragment::new(Node::ListItem, children));
            if item_saw_blank {
                tight = false;
            }

            j = k;
            if j >= self.lines.len() {
                break;
            }
            let Some(next_marker) = parse_list_marker(self.lines[j].text) else {
                break;
            };
            if next_marker.ordered != ordered || next_marker.indent_cols != list_indent {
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

    fn try_parse_table(&self, start: usize) -> Option<(Fragment, usize)> {
        let separator = self.lines.get(start + 1)?;
        let alignments = parse_table_separator(separator.text)?;
        let header_cells = split_table_row(self.lines[start].text);
        if header_cells.is_empty() || header_cells.len() != alignments.len() {
            return None;
        }

        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut j = start + 2;
        while j < self.lines.len() {
            let line = &self.lines[j];
            if line.text.trim().is_empty() {
                break;
            }
            let (indent_cols, _) = leading_indent_columns(line.text);
            if indent_cols >= 4 {
                break;
            }
            if starts_block_like(line.text, self.placeholders) {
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
            .map(|(index, cell)| self.table_cell(true, alignments[index], cell))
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
                        .map(|(index, cell)| self.table_cell(false, alignments[index], cell))
                        .collect();
                    Fragment::new(Node::TableRow, cell_fragments)
                })
                .collect();
            children.push(Fragment::new(Node::TableBody, body_rows));
        }

        Some((Fragment::new(Node::Table { alignments }, children), j))
    }

    fn table_cell(&self, header: bool, align: TableAlignment, text: &str) -> Fragment {
        let children = parse_inline_with_scope(text, self.scope, self.placeholders);
        Fragment::new(
            Node::TableCell {
                header,
                align: Some(align),
            },
            children,
        )
    }
}

/// A fenced code block opener.
struct FenceOpen {
    marker: char,
    len: usize,
    indent_cols: usize,
    info: String,
}

fn parse_fence_open(text: &str) -> Option<FenceOpen> {
    let (indent_cols, indent_bytes) = leading_indent_columns(text);
    if indent_cols > 3 {
        return None;
    }
    let rest = &text[indent_bytes..];
    let marker = match rest.chars().next()? {
        '`' => '`',
        '~' => '~',
        _ => return None,
    };
    let len = rest.chars().take_while(|&ch| ch == marker).count();
    if len < 3 {
        return None;
    }
    let info = rest[len..].trim().to_string();
    if marker == '`' && info.contains('`') {
        return None;
    }
    Some(FenceOpen {
        marker,
        len,
        indent_cols,
        info,
    })
}

fn is_fence_close(text: &str, marker: char, min_len: usize) -> bool {
    let (indent_cols, indent_bytes) = leading_indent_columns(text);
    if indent_cols > 3 {
        return false;
    }
    let rest = &text[indent_bytes..];
    let count = rest.chars().take_while(|&ch| ch == marker).count();
    count >= min_len && rest[count..].trim().is_empty()
}

fn parse_heading(text: &str) -> Option<(u8, String)> {
    let (indent_cols, indent_bytes) = leading_indent_columns(text);
    if indent_cols > 3 {
        return None;
    }
    let rest = &text[indent_bytes..];
    let hashes = rest.chars().take_while(|&ch| ch == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let after = &rest[hashes..];
    if !after.is_empty() && !after.starts_with([' ', '\t']) {
        return None;
    }
    let after = after.strip_prefix([' ', '\t']).unwrap_or(after);
    let mut title = after.trim_end();
    let closing = title.chars().rev().take_while(|&ch| ch == '#').count();
    if closing > 0 {
        let before = &title[..title.len() - closing];
        if before.ends_with([' ', '\t']) {
            title = before.trim_end();
        }
    }
    Some((hashes as u8, title.to_string()))
}

fn is_hr(text: &str) -> bool {
    let (indent_cols, indent_bytes) = leading_indent_columns(text);
    if indent_cols > 3 {
        return false;
    }
    let rest = &text[indent_bytes..];
    let mut marker = None;
    let mut count = 0usize;
    for ch in rest.chars() {
        match ch {
            ' ' | '\t' => {}
            '*' | '-' | '_' => {
                if marker.is_some_and(|m| m != ch) {
                    return false;
                }
                marker = Some(ch);
                count += 1;
            }
            _ => return false,
        }
    }
    count >= 3
}

fn strip_quote_marker(text: &str) -> Option<String> {
    let (indent_cols, indent_bytes) = leading_indent_columns(text);
    if indent_cols > 3 {
        return None;
    }
    let rest = text[indent_bytes..].strip_prefix('>')?;
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    Some(rest.to_string())
}

struct ListMarker {
    ordered: bool,
    start: Option<u64>,
    indent_cols: usize,
    content_indent: usize,
    content_start: usize,
}

fn parse_list_marker(text: &str) -> Option<ListMarker> {
    let (indent_cols, indent_bytes) = leading_indent_columns(text);
    if indent_cols > 3 {
        return None;
    }
    let rest = &text[indent_bytes..];
    let first = rest.chars().next()?;

    let (ordered, start, marker_width) = if matches!(first, '-' | '+' | '*') {
        (false, None, 1usize)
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
        (true, Some(number), digits + 1)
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
        start,
        indent_cols,
        content_indent,
        content_start: indent_bytes + marker_width + content_start_after_marker,
    })
}

fn leading_indent_columns(text: &str) -> (usize, usize) {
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

fn strip_columns(text: &str, max_cols: usize) -> &str {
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
fn indent_width(text: &str) -> usize {
    text.chars().take_while(|ch| ch.is_whitespace()).count()
}

fn interrupts_paragraph(text: &str, placeholders: bool) -> bool {
    parse_header_with_placeholders(text, placeholders).is_some()
        || parse_fence_open(text).is_some()
        || parse_heading(text).is_some()
        || is_hr(text)
        || strip_quote_marker(text).is_some()
        || list_can_interrupt_paragraph(text)
}

fn starts_block_like(text: &str, placeholders: bool) -> bool {
    parse_header_with_placeholders(text, placeholders).is_some()
        || parse_fence_open(text).is_some()
        || parse_heading(text).is_some()
        || is_hr(text)
        || strip_quote_marker(text).is_some()
        || parse_list_marker(text).is_some()
}

fn list_can_interrupt_paragraph(text: &str) -> bool {
    let Some(marker) = parse_list_marker(text) else {
        return false;
    };
    if marker.ordered && marker.start != Some(1) {
        return false;
    }
    !text[marker.content_start..].trim().is_empty()
}

fn join_lines(lines: &[(String, bool)]) -> String {
    let mut out = String::new();
    for (text, has_newline) in lines {
        out.push_str(text);
        if *has_newline {
            out.push('\n');
        }
    }
    out
}

/// Splits one pipe-table row into trimmed cell strings.
fn split_table_row(input: &str) -> Vec<String> {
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

fn ends_with_unescaped_pipe(text: &str) -> bool {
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

fn parse_table_separator(line: &str) -> Option<Vec<TableAlignment>> {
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

#[cfg(test)]
mod test;
