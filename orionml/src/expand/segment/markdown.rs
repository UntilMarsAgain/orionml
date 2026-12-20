//! Leaf Markdown block recognizers (headings, fences, rules, quote markers).

use super::util::leading_indent_columns;

/// A fenced code block opener.
pub(super) struct FenceOpen {
    pub(super) marker: char,
    pub(super) len: usize,
    pub(super) indent_cols: usize,
    pub(super) info: String,
}

pub(super) fn parse_fence_open(text: &str) -> Option<FenceOpen> {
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

pub(super) fn is_fence_close(text: &str, marker: char, min_len: usize) -> bool {
    let (indent_cols, indent_bytes) = leading_indent_columns(text);
    if indent_cols > 3 {
        return false;
    }
    let rest = &text[indent_bytes..];
    let count = rest.chars().take_while(|&ch| ch == marker).count();
    count >= min_len && rest[count..].trim().is_empty()
}

pub(super) fn parse_heading(text: &str) -> Option<(u8, String)> {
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
    let stripped = after.strip_prefix([' ', '\t']);
    let had_separator = stripped.is_some();
    let after = stripped.unwrap_or(after);
    let mut title = after.trim_end();
    let closing = title.chars().rev().take_while(|&ch| ch == '#').count();
    if closing > 0 {
        let before = &title[..title.len() - closing];
        if before.ends_with([' ', '\t']) || (before.is_empty() && had_separator) {
            title = before.trim_end();
        }
    }
    Some((hashes as u8, title.to_string()))
}

pub(super) fn is_hr(text: &str) -> bool {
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

pub(super) fn strip_quote_marker(text: &str) -> Option<String> {
    let (indent_cols, indent_bytes) = leading_indent_columns(text);
    if indent_cols > 3 {
        return None;
    }
    let rest = text[indent_bytes..].strip_prefix('>')?;
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    Some(rest.to_string())
}
