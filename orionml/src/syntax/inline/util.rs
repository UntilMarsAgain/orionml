//! Inline helper scanners (code spans, math, entities, wikilinks, delimiters).

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::syntax::ast::{Fragment, Node};

/// Scans an inline code span starting at `rest` whose opening backtick run
/// has length `n`. Returns `(content, consumed_bytes)` if a closing run of
/// exactly `n` backticks exists.
pub(super) fn scan_code_span(rest: &str, n: usize) -> Option<(String, usize)> {
    let bytes = rest.as_bytes();
    let mut i = n;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let mut run = 0usize;
            while i + run < bytes.len() && bytes[i + run] == b'`' {
                run += 1;
            }
            if run == n {
                let raw = &rest[n..i];
                let mut content = raw.replace('\n', " ");
                if content.starts_with(' ')
                    && content.ends_with(' ')
                    && content.chars().any(|c| c != ' ')
                {
                    content = content[1..content.len() - 1].to_string();
                }
                return Some((content, i + n));
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

/// Parses an internal wiki link `[[target|display]]` at the start of `rest`.
pub(super) fn scan_wikilink(
    rest: &str,
    scope: Option<&crate::syntax::scope::Scope>,
) -> Option<(Fragment, usize)> {
    let body = rest.strip_prefix("[[")?;
    let end = body.find("]]")?;
    let inner = &body[..end];
    let resolved;
    let inner = match scope {
        Some(scope) => {
            resolved = crate::syntax::scope::resolve_placeholders_literal(inner, scope);
            resolved.as_str()
        }
        None => inner,
    };
    let (target, display) = match inner.split_once('|') {
        Some((target, display)) => (target, display),
        None => (inner, inner),
    };
    if target.is_empty() || display.is_empty() {
        return None;
    }
    let node = Node::WikiLink {
        target: target.to_string(),
    };
    let children = vec![Fragment::leaf(Node::Text {
        content: display.to_string(),
    })];
    Some((Fragment::new(node, children), 2 + end + 2))
}

/// Parses `$…$` or `$$…$$` at the start of `rest`.
pub(super) fn parse_math(rest: &str) -> Option<(String, bool, usize)> {
    if let Some(body) = rest.strip_prefix("$$") {
        if let Some(end) = find_closing_delimiter(body, "$$", false) {
            let raw = &body[..end];
            let tex = raw.trim();
            if !tex.is_empty() {
                return Some((tex.to_string(), true, 4 + end));
            }
        }
    }

    let body = rest.strip_prefix('$')?;
    let end = find_closing_delimiter(body, "$", false)?;
    let tex = &body[..end];
    if tex.is_empty() || tex.starts_with(char::is_whitespace) || tex.ends_with(char::is_whitespace)
    {
        return None;
    }
    Some((tex.to_string(), false, 2 + end))
}

/// Finds the next unescaped occurrence of `needle` in `haystack`.
///
/// A backslash followed by ASCII punctuation escapes the next character.
/// When `skip_code` is true, code spans are skipped as well: their contents
/// are literal text and cannot close an enclosing inline construct.
pub(super) fn find_closing_delimiter(
    haystack: &str,
    needle: &str,
    skip_code: bool,
) -> Option<usize> {
    let mut i = 0usize;
    while i < haystack.len() {
        let rest = &haystack[i..];
        let ch = rest.chars().next()?;
        if ch == '\\' {
            if let Some(next) = rest[1..].chars().next() {
                if next.is_ascii_punctuation() {
                    i += 1 + next.len_utf8();
                    continue;
                }
            }
            i += 1;
            continue;
        }
        if skip_code && ch == '`' {
            let n = rest.bytes().take_while(|&b| b == b'`').count();
            if let Some((_, used)) = scan_code_span(rest, n) {
                i += used;
            } else {
                i += n;
            }
            continue;
        }
        if rest.starts_with(needle) {
            return Some(i);
        }
        i += ch.len_utf8();
    }
    None
}

/// Decodes an HTML entity at the start of `rest` (`&name;`, `&#123;`,
/// `&#x1F600;`) if it is valid.
pub(super) fn decode_entity(rest: &str) -> Option<(String, usize)> {
    let bytes = rest.as_bytes();
    if bytes.first() != Some(&b'&') {
        return None;
    }

    if bytes.get(1) == Some(&b'#') {
        let (radix, start) = match bytes.get(2) {
            Some(b'x') | Some(b'X') => (16u32, 3usize),
            _ => (10u32, 2usize),
        };
        let mut i = start;
        while i < bytes.len() {
            let byte = bytes[i];
            let is_digit = if radix == 16 {
                byte.is_ascii_hexdigit()
            } else {
                byte.is_ascii_digit()
            };
            if !is_digit {
                break;
            }
            i += 1;
        }
        if i == start || bytes.get(i) != Some(&b';') {
            return None;
        }
        let digits = &rest[start..i];
        let value = u32::from_str_radix(digits, radix).ok()?;
        let ch = char::from_u32(value)?;
        return Some((ch.to_string(), i + 1));
    }

    let mut i = 1usize;
    while i < bytes.len() && bytes[i].is_ascii_alphanumeric() && i < 40 {
        i += 1;
    }
    if i == 1 || bytes.get(i) != Some(&b';') {
        return None;
    }
    let candidate = &rest[..=i];
    let decoded = *named_entities().get(candidate)?;
    Some((decoded.to_string(), i + 1))
}

/// The HTML5 named entities table, restricted to the `&name;` forms.
fn named_entities() -> &'static HashMap<&'static str, &'static str> {
    static NAMED: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    NAMED.get_or_init(|| {
        entities::ENTITIES
            .iter()
            .filter(|entity| entity.entity.ends_with(';'))
            .map(|entity| (entity.entity, entity.characters))
            .collect()
    })
}
