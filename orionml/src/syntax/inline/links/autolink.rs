//! Angle and bare-URL autolinks, plus human-readable display text.

use super::{link, text};
use crate::syntax::ast::Fragment;

/// Tries to parse an angle autolink (`<scheme:…>` or `<user@example.com>`)
/// at the start of `rest`.
pub(crate) fn try_angle_autolink(rest: &str) -> Option<(Fragment, usize)> {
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
pub(crate) fn try_bare_url(source: &str, pos: usize) -> Option<(Fragment, usize)> {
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
