//! Inline links, images, angle autolinks and bare URL autolinks.

use crate::syntax::ast::{Fragment, Node};
use crate::syntax::scope::Scope;

use super::{parse_span, scan_code_span};

/// Builds a leaf text fragment.
fn text(content: String) -> Fragment {
    Fragment::leaf(Node::Text { content })
}

/// Builds a link fragment with the given target, title and children.
fn link(target: String, title: Option<String>, children: Vec<Fragment>) -> Fragment {
    Fragment::new(Node::Link { target, title }, children)
}

/// Reads the character starting at byte offset `byte` in `input`.
fn char_at(input: &str, byte: usize) -> Option<char> {
    input.get(byte..)?.chars().next()
}

/// Tries to parse an angle autolink (`<scheme:…>` or `<user@example.com>`)
/// at the start of `rest`.
pub(super) fn try_angle_autolink(rest: &str) -> Option<(Fragment, usize)> {
    let body = rest.strip_prefix('<')?;
    let end = body.find('>')?;
    let content = &body[..end];
    if content.contains('<') || content.chars().any(char::is_whitespace) {
        return None;
    }

    if is_uri_autolink(content) {
        let display = human_readable_address(content);
        let fragment = link(content.to_string(), None, vec![text(display)]);
        return Some((fragment, end + 2));
    }

    if is_email_autolink(content) {
        let target = format!("mailto:{content}");
        let fragment = link(target, None, vec![text(content.to_string())]);
        return Some((fragment, end + 2));
    }

    None
}

/// Whether `content` matches `scheme:rest` for an angle URI autolink.
fn is_uri_autolink(content: &str) -> bool {
    let Some(colon) = content.find(':') else {
        return false;
    };
    let scheme = &content[..colon];
    if scheme.len() < 2 || scheme.len() > 32 {
        return false;
    }
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return false;
    }
    // The rest may be any characters except whitespace, `<`, `>` (all
    // already excluded by the caller for `<`/`>` and checked above).
    let rest = &content[colon + 1..];
    !rest
        .chars()
        .any(|c| c.is_whitespace() || c == '<' || c == '>')
}

/// Whether `content` is a valid `<user@example.com>` email autolink.
fn is_email_autolink(content: &str) -> bool {
    let Some((local, domain)) = content.split_once('@') else {
        return false;
    };
    if local.is_empty()
        || domain.is_empty()
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
    {
        return false;
    }
    let local_allowed = |c: char| c.is_ascii_alphanumeric() || ".!#$%&'*+/=?^_`{|}~-".contains(c);
    if !local.chars().all(local_allowed) {
        return false;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    labels.iter().all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

/// Tries to parse a bare URL (`http://…`, `https://…`, `ftp://…`) at `pos`.
pub(super) fn try_bare_url(source: &str, pos: usize) -> Option<(Fragment, usize)> {
    if pos > 0 {
        if let Some(previous) = source[..pos].chars().next_back() {
            if previous.is_alphanumeric() {
                return None;
            }
        }
    }
    let rest = &source[pos..];
    let scheme_len = ["https://", "http://", "ftp://"]
        .iter()
        .find(|scheme| {
            rest.get(..scheme.len())
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(scheme))
        })
        .map(|scheme| scheme.len())?;

    let end = rest
        .char_indices()
        .find(|&(_, c)| c.is_whitespace() || c == '<' || c == '>')
        .map(|(i, _)| i)
        .unwrap_or(rest.len());
    let candidate = &rest[..end];
    let trimmed_len = trim_url_end(candidate);
    let raw = &candidate[..trimmed_len];
    if raw.len() <= scheme_len {
        return None;
    }

    let display = human_readable_address(raw);
    let fragment = link(raw.to_string(), None, vec![text(display)]);
    Some((fragment, raw.len()))
}

/// Returns the byte length of `candidate` after trimming trailing ASCII
/// punctuation and unmatched closing brackets.
fn trim_url_end(candidate: &str) -> usize {
    let mut chars: Vec<char> = candidate.chars().collect();
    while let Some(&last) = chars.last() {
        let remove = match last {
            '.' | ',' | ':' | ';' | '!' | '?' | '\'' | '"' => true,
            ')' => {
                chars.iter().filter(|&&c| c == ')').count()
                    > chars.iter().filter(|&&c| c == '(').count()
            }
            ']' => {
                chars.iter().filter(|&&c| c == ']').count()
                    > chars.iter().filter(|&&c| c == '[').count()
            }
            '}' => {
                chars.iter().filter(|&&c| c == '}').count()
                    > chars.iter().filter(|&&c| c == '{').count()
            }
            _ => false,
        };
        if !remove {
            break;
        }
        chars.pop();
    }
    chars.iter().map(|c| c.len_utf8()).sum()
}

/// Tries to parse an inline link `[text](target "title")` at `rest` (which
/// starts with `[`). Reference-style links are intentionally not supported.
pub(super) fn try_inline_link(
    rest: &str,
    scope: &Scope,
    placeholders: bool,
) -> Option<(Fragment, usize)> {
    let after_open = rest.strip_prefix('[')?;
    let close_rel = find_closing_bracket(after_open)?;
    let close = 1 + close_rel; // index of `]` in `rest`
    let after_bracket = &rest[close + 1..];
    let after_paren = after_bracket.strip_prefix('(')?;
    let (target, title, dest_used) = parse_destination_title(after_paren)?;

    let inner = &rest[1..close];
    let children = parse_span(inner, false, scope, placeholders);
    let fragment = link(target, title, children);
    let used = (close + 1) + 1 + dest_used;
    Some((fragment, used))
}

/// Tries to parse an image `![alt](target "title")` at `rest` (which starts
/// with `![`).
pub(super) fn try_image(
    rest: &str,
    scope: &Scope,
    placeholders: bool,
) -> Option<(Fragment, usize)> {
    if !rest.starts_with("![") {
        return None;
    }
    let (link_fragment, link_used) = try_inline_link(&rest[1..], scope, placeholders)?;
    let Node::Link { target, title } = link_fragment.node else {
        return None;
    };
    let alt = plain_text(&link_fragment.children);
    let fragment = Fragment::leaf(Node::Image { target, title, alt });
    Some((fragment, 1 + link_used))
}

/// Finds the `]` matching the `[` that precedes `input`, skipping escaped
/// brackets, code spans and nested brackets.
fn find_closing_bracket(input: &str) -> Option<usize> {
    let mut depth = 1usize;
    let mut i = 0usize;
    while i < input.len() {
        let byte = input.as_bytes()[i];
        match byte {
            b'\\' => {
                if let Some(next) = char_at(input, i + 1) {
                    if next.is_ascii_punctuation() {
                        i += 1 + next.len_utf8();
                        continue;
                    }
                }
                i += 1;
            }
            b'`' => {
                let n = input[i..].bytes().take_while(|&b| b == b'`').count();
                if let Some((_, used)) = scan_code_span(&input[i..], n) {
                    i += used;
                } else {
                    i += n;
                }
            }
            b'[' => {
                depth += 1;
                i += 1;
            }
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
                i += 1;
            }
            _ => {
                let ch = char_at(input, i)?;
                i += ch.len_utf8();
            }
        }
    }
    None
}

/// Parses `target`, optional `title`, and the closing `)` of a link
/// (starting right after the opening `(`). Returns `(target, title,
/// consumed_bytes)` where `consumed_bytes` includes the closing `)`.
fn parse_destination_title(input: &str) -> Option<(String, Option<String>, usize)> {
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
            if let Some(next) = char_at(input, i + 1) {
                if next.is_ascii_punctuation() {
                    i += 1 + next.len_utf8();
                    continue;
                }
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
            if let Some(next) = char_at(input, i + 1) {
                if next.is_ascii_punctuation() {
                    out.push(next);
                    i += 1 + next.len_utf8();
                    continue;
                }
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
            if let Some(next) = char_at(input, i + 1) {
                if next.is_ascii_punctuation() {
                    out.push(next);
                    i += 1 + next.len_utf8();
                    continue;
                }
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
            if let Some(next) = char_at(input, i + 1) {
                if next.is_ascii_punctuation() {
                    out.push(next);
                    i += 1 + next.len_utf8();
                    continue;
                }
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

/// Collects the plain text of inline fragments (inline markup stripped).
fn plain_text(fragments: &[Fragment]) -> String {
    let mut out = String::new();
    for fragment in fragments {
        match &fragment.node {
            Node::Text { content } | Node::Code { content } => out.push_str(content),
            Node::Image { alt, .. } => out.push_str(alt),
            Node::Math { tex, .. } => out.push_str(tex),
            Node::HardBreak | Node::SoftBreak => out.push('\n'),
            _ if !fragment.children.is_empty() => out.push_str(&plain_text(&fragment.children)),
            _ => {}
        }
    }
    out
}

/// Builds the human-readable display text of an autolink target (3.13.3).
pub(super) fn human_readable_address(url: &str) -> String {
    let mut text = percent_decode(url);
    if !text.contains('?') && !text.contains('#') && text.ends_with('/') {
        text.pop();
    }
    for scheme in ["https://", "http://", "mailto:"] {
        if text
            .get(..scheme.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(scheme))
        {
            text = text[scheme.len()..].to_string();
            break;
        }
    }
    if text.chars().count() <= 50 {
        return text;
    }

    // First omit middle path segments: `/foo/bar/baz` -> `/foo/…/baz`.
    if let Some(slash) = text.find('/') {
        let (domain, path) = text.split_at(slash);
        let segments: Vec<&str> = path.split('/').collect();
        if segments.len() > 3 {
            let first = segments[1];
            let last = segments.last().copied().unwrap_or("");
            text = format!("{domain}/{first}/…/{last}");
        }
    }
    if text.chars().count() <= 50 {
        return text;
    }

    // Then omit higher-level subdomains: `a.b.example.com` -> `…example.com`.
    if let Some(slash) = text.find('/') {
        let (domain, rest) = text.split_at(slash);
        let labels: Vec<&str> = domain.split('.').collect();
        if labels.len() > 2 {
            let tail = format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1]);
            text = format!("…{tail}{rest}");
        }
    } else {
        let labels: Vec<&str> = text.split('.').collect();
        if labels.len() > 2 {
            let tail = format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1]);
            text = format!("…{tail}");
        }
    }
    if text.chars().count() <= 50 {
        return text;
    }

    let mut out: String = text.chars().take(49).collect();
    out.push('…');
    out
}

/// Percent-decodes valid `%XX` sequences; invalid `%` is kept literally.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2])) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Decodes one ASCII hex digit.
fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
