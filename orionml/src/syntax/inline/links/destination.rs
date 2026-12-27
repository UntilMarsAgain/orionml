//! Link destination and title parsing.

use super::char_at;

/// Parses the destination and optional title of a link reference definition
/// (the text after `[label]:`). The whole tail must be consumed.
pub(crate) fn parse_definition_tail(input: &str) -> Option<(String, Option<String>)> {
    let mut i = 0usize;
    skip_whitespace(input, &mut i);
    let target = match char_at(input, i) {
        Some('<') => {
            let (value, next) = parse_angle_target(input, i)?;
            i = next;
            value
        }
        Some(ch) if !ch.is_whitespace() => {
            let (value, next) = parse_bare_target(input, i)?;
            i = next;
            value
        }
        _ => return None,
    };
    let had_space = skip_whitespace(input, &mut i);
    if i == input.len() {
        return Some((target, None));
    }
    if !had_space {
        return None;
    }
    let (title, next) = parse_title(input, i)?;
    i = next;
    skip_whitespace(input, &mut i);
    if i != input.len() {
        return None;
    }
    Some((target, Some(title)))
}

/// Parses `target`, optional `title`, and the closing `)` of a link
/// (starting right after the opening `(`). Returns `(target, title,
/// consumed_bytes)` where `consumed_bytes` includes the closing `)`.
pub(super) fn parse_destination_title(input: &str) -> Option<(String, Option<String>, usize)> {
    if let Some(result) = parse_standard_destination_title(input) {
        return Some(result);
    }
    parse_space_encoded_target(input)
}

/// Standard parse of `target "title")` with an unbracketed target (no
/// spaces) or an angle target.
fn parse_standard_destination_title(input: &str) -> Option<(String, Option<String>, usize)> {
    let mut i = 0usize;
    while matches!(char_at(input, i), Some(' ' | '\t')) {
        i += 1;
    }
    let target = match char_at(input, i) {
        Some(')') => return Some((String::new(), None, i + 1)),
        Some('<') => {
            let (value, next) = parse_angle_target(input, i)?;
            i = next;
            value
        }
        Some(_) => {
            let (value, next) = parse_bare_target(input, i)?;
            i = next;
            value
        }
        None => return None,
    };

    let had_space = skip_whitespace(input, &mut i);
    if char_at(input, i) == Some(')') {
        return Some((target, None, i + 1));
    }
    if !had_space {
        return None;
    }
    let (title, next) = parse_title(input, i)?;
    i = next;
    skip_whitespace(input, &mut i);
    if char_at(input, i) != Some(')') {
        return None;
    }
    Some((target, Some(title), i + 1))
}

/// Parses the fallback used for targets containing raw spaces: if the whole
/// parenthesized region up to the closing `)` has no quotes/newlines, all
/// spaces become `%20` (matching the target space encoding preprocessing).
fn parse_space_encoded_target(input: &str) -> Option<(String, Option<String>, usize)> {
    let first = char_at(input, 0)?;
    if first.is_whitespace() || first == '<' {
        return None;
    }

    let mut i = 0usize;
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut has_space = false;
    let mut has_quote = false;
    while i < input.len() {
        let ch = char_at(input, i)?;
        if ch == '\n' || ch == '\r' {
            return None;
        }
        if ch == '\\' {
            if let Some(next) = char_at(input, i + 1)
                && next.is_ascii_punctuation()
            {
                i += 1 + next.len_utf8();
                continue;
            }
            i += 1;
            continue;
        }
        if let Some(active) = quote {
            if ch == active {
                quote = None;
            }
            i += ch.len_utf8();
            continue;
        }
        match ch {
            '"' | '\'' => {
                has_quote = true;
                quote = Some(ch);
                i += 1;
            }
            '(' => {
                depth += 1;
                i += 1;
            }
            ')' if depth == 0 => {
                if has_quote || !has_space {
                    return None;
                }
                let segment = &input[..i];
                let target = segment.replace(' ', "%20");
                return Some((target, None, i + 1));
            }
            ')' => {
                depth -= 1;
                i += 1;
            }
            ' ' => {
                has_space = true;
                i += 1;
            }
            _ => i += ch.len_utf8(),
        }
    }
    None
}

/// Parses an angle-bracket target starting at `<`.
fn parse_angle_target(input: &str, start: usize) -> Option<(String, usize)> {
    let mut i = start + 1;
    let mut out = String::new();
    while i < input.len() {
        let ch = char_at(input, i)?;
        if ch == '\n' || ch == '\r' {
            return None;
        }
        if ch == '\\' {
            if let Some(next) = char_at(input, i + 1)
                && next.is_ascii_punctuation()
            {
                out.push(next);
                i += 1 + next.len_utf8();
                continue;
            }
            out.push('\\');
            i += 1;
            continue;
        }
        if ch == '>' {
            return Some((out, i + 1));
        }
        if ch == '<' {
            return None;
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    None
}

/// Parses a bare target (no spaces, balanced parentheses, backslash escapes).
fn parse_bare_target(input: &str, start: usize) -> Option<(String, usize)> {
    let mut i = start;
    let mut out = String::new();
    let mut depth = 0usize;
    while i < input.len() {
        let ch = char_at(input, i)?;
        if ch == '\n' || ch == '\r' {
            return None;
        }
        if ch.is_whitespace() || (ch == ')' && depth == 0) {
            break;
        }
        if ch == '\\' {
            if let Some(next) = char_at(input, i + 1)
                && next.is_ascii_punctuation()
            {
                out.push(next);
                i += 1 + next.len_utf8();
                continue;
            }
            out.push('\\');
            i += 1;
            continue;
        }
        match ch {
            '(' => {
                depth += 1;
                out.push(ch);
                i += 1;
            }
            ')' => {
                depth -= 1;
                out.push(ch);
                i += 1;
            }
            _ => {
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    if i == start {
        return None;
    }
    Some((out, i))
}

/// Skips whitespace starting at `*i`; returns whether anything was skipped.
fn skip_whitespace(input: &str, i: &mut usize) -> bool {
    let start = *i;
    while let Some(ch) = char_at(input, *i) {
        if ch.is_whitespace() {
            *i += ch.len_utf8();
        } else {
            break;
        }
    }
    *i != start
}

/// Parses a link title delimited by `"…"`, `'…'` or `(…)`.
fn parse_title(input: &str, start: usize) -> Option<(String, usize)> {
    let open = char_at(input, start)?;
    let close = match open {
        '"' => '"',
        '\'' => '\'',
        '(' => ')',
        _ => return None,
    };
    let mut i = start + open.len_utf8();
    let mut out = String::new();
    while i < input.len() {
        let ch = char_at(input, i)?;
        if ch == '\n' || ch == '\r' {
            return None;
        }
        if ch == '\\' {
            if let Some(next) = char_at(input, i + 1)
                && next.is_ascii_punctuation()
            {
                out.push(next);
                i += 1 + next.len_utf8();
                continue;
            }
            out.push('\\');
            i += 1;
            continue;
        }
        if ch == close {
            return Some((out, i + 1));
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    None
}
