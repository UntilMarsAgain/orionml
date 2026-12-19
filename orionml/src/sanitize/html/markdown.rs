//! Lifting `<markdown>` slots out of raw HTML before the first sanitize pass.

use super::rules::MARKER_TAG;

/// Placeholder element used for a `<markdown>` slot in the sanitize skeleton.
pub(super) fn marker(index: usize) -> String {
    format!("<{MARKER_TAG} data-i=\"{index}\"></{MARKER_TAG}>")
}

/// Extracts top-level `<markdown>...</markdown>` bodies byte-for-byte and
/// replaces each with a marker element.
///
/// Nested `<markdown>` tags are matched by depth. An unclosed opening tag is
/// left as ordinary HTML so it cannot swallow the rest of the input.
pub(super) fn lift_markdown(source: &str) -> (String, Vec<String>) {
    let lower = source.to_ascii_lowercase();
    let mut out = String::with_capacity(source.len());
    let mut slots: Vec<String> = Vec::new();
    let mut cursor = 0usize;

    while let Some(open) = find_tag(&lower, cursor, "markdown") {
        let (body_from, close_tag) = match find_close(&lower, open) {
            Some(pair) => pair,
            None => break,
        };
        let body_end = close_tag;
        let body = source[body_from..body_end].to_string();
        let slot = slots.len();
        slots.push(body);

        out.push_str(&source[cursor..open]);
        out.push_str(&marker(slot));
        cursor = body_end;
    }
    out.push_str(&source[cursor..]);
    (out, slots)
}

fn find_tag(haystack: &str, from: usize, name: &str) -> Option<usize> {
    let mut at = from;
    while let Some(found) = haystack[at..].find('<') {
        let start = at + found;
        let rest = &haystack[start + 1..];
        if !rest.starts_with(name) {
            at = start + 1;
            continue;
        }
        let after = rest[name.len()..].chars().next();
        if matches!(
            after,
            None | Some(' ') | Some('\t') | Some('\n') | Some('\r') | Some('>')
        ) || rest[name.len()..].starts_with('/')
        {
            return Some(start);
        }
        at = start + 1;
    }
    None
}

fn find_close(haystack: &str, open: usize) -> Option<(usize, usize)> {
    let body_from = skip_tag(haystack, open);
    let mut depth = 0usize;
    let mut at = body_from;
    loop {
        let next_open = find_tag(haystack, at, "markdown");
        let next_close = find_tag(haystack, at, "/markdown");
        match (next_open, next_close) {
            (Some(o), Some(c)) if o < c => {
                depth += 1;
                at = skip_tag(haystack, o);
            }
            (Some(o), None) => {
                depth += 1;
                at = skip_tag(haystack, o);
            }
            (_, Some(c)) => {
                at = c;
                if depth == 0 {
                    return Some((body_from, at));
                }
                depth -= 1;
                at = skip_tag(haystack, c);
            }
            (None, None) => return None,
        }
    }
}

fn skip_tag(haystack: &str, start: usize) -> usize {
    let bytes = haystack.as_bytes();
    let mut at = start + 1;
    let mut quote: Option<u8> = None;
    while at < bytes.len() {
        let byte = bytes[at];
        match quote {
            Some(open) if byte == open => quote = None,
            Some(_) => {}
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            None if byte == b'>' => return at + 1,
            None => {}
        }
        at += 1;
    }
    haystack.len()
}

#[cfg(test)]
mod tests {
    use super::{lift_markdown, marker};

    #[test]
    fn lifts_markdown_byte_for_byte() {
        let body = "写的是 &lt;b&gt; 不是标签\n\n<!-- 注释 -->\n<div 没闭合\n**加粗** & 别的";
        let source = format!("<p>前</p><markdown>{body}</markdown><p>后</p>");
        let (skeleton, slots) = lift_markdown(&source);
        assert_eq!(slots.len(), 1, "{skeleton}");
        assert_eq!(slots[0], body);
        assert!(!skeleton.contains("<markdown"), "{skeleton}");
        assert!(skeleton.contains(&marker(0)), "{skeleton}");
    }

    #[test]
    fn lift_respects_nesting_and_unclosed_tags() {
        let source = "<markdown>外<markdown>内</markdown>尾</markdown>";
        let (_, slots) = lift_markdown(source);
        assert_eq!(slots, vec!["外<markdown>内</markdown>尾"]);
        let (_, slots) = lift_markdown("<p>前</p><markdown>后面");
        assert!(slots.is_empty());
    }
}
