//! Footnote label normalization and inline reference parsing.

/// Normalizes a footnote label for definition/reference matching.
///
/// Like CommonMark link labels, surrounding whitespace is trimmed, internal
/// whitespace runs collapse to one space, and case is folded. Returns `None`
/// for labels that are empty after trimming.
pub(crate) fn normalize_label(label: &str) -> Option<String> {
    let mut normalized = String::new();
    let mut pending_space = false;
    for ch in label.trim().chars() {
        if ch.is_whitespace() {
            pending_space = true;
            continue;
        }
        if pending_space && !normalized.is_empty() {
            normalized.push(' ');
        }
        pending_space = false;
        normalized.extend(ch.to_lowercase());
    }
    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

/// Parses a footnote reference `[^label]` at the start of `rest`.
///
/// Returns the raw label (preserving the source spelling for fallback output)
/// and the number of consumed bytes. Labels must be non-empty, must not span
/// lines, and may not contain brackets.
pub(crate) fn parse_reference(rest: &str) -> Option<(String, usize)> {
    let body = rest.strip_prefix("[^")?;
    let close = body.find(']')?;
    let label = &body[..close];
    if label.contains('\n') || label.contains('\r') || label.contains('[') {
        return None;
    }
    normalize_label(label)?;
    Some((label.to_string(), 2 + close + 1))
}

/// Parses a footnote definition header `[^label]:` after leading
/// indentation has already been removed.
///
/// Returns `(normalized_label, consumed_bytes)` where `consumed_bytes`
/// covers the header including the trailing colon.
pub(crate) fn parse_definition_header(rest: &str) -> Option<(String, usize)> {
    let body = rest.strip_prefix("[^")?;
    let close = body.find(']')?;
    let label = &body[..close];
    if label.contains('\n') || label.contains('\r') || label.contains('[') {
        return None;
    }
    let after_close = &body[close + 1..];
    if !after_close.starts_with(':') {
        return None;
    }
    let normalized = normalize_label(label)?;
    Some((normalized, 2 + close + 1 + 1))
}
