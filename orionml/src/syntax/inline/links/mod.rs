//! Inline links, images, angle autolinks and bare URL autolinks.

use super::parse_span;
use super::util::scan_code_span;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::scope::Scope;
pub(crate) use destination::parse_definition_tail;
use destination::parse_destination_title;

pub(super) use autolink::{try_angle_autolink, try_bare_url};

mod autolink;
mod destination;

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

/// Parses a reference-style link or image start at `rest`, which must start
/// with `[`. Returns `(inner_text, normalized_label, fallback_suffix,
/// consumed_bytes)`.
fn reference_parts(rest: &str) -> Option<(&str, String, String, usize)> {
    let after_open = rest.strip_prefix('[')?;
    if after_open.starts_with('^') {
        return None;
    }
    let close_rel = find_closing_bracket(after_open)?;
    let close = 1 + close_rel;
    let inner = &rest[1..close];
    if inner.trim().is_empty() || inner.starts_with('[') {
        return None;
    }
    let after = &rest[close + 1..];
    if after.starts_with('(') {
        return None;
    }
    let (raw_label, suffix, extra) = if let Some(after_ref_open) = after.strip_prefix('[') {
        let ref_close = after_ref_open.find(']')?;
        let ref_inner = &after_ref_open[..ref_close];
        if ref_inner.contains('[') || ref_inner.contains('\n') || ref_inner.contains('\r') {
            return None;
        }
        let extra = 1 + ref_close + 1;
        let suffix = after[..extra].to_string();
        let label = if ref_inner.trim().is_empty() {
            inner
        } else {
            ref_inner
        };
        (label, suffix, extra)
    } else {
        (inner, String::new(), 0)
    };
    let label = crate::syntax::footnote::normalize_label(raw_label)?;
    Some((inner, label, suffix, close + 1 + extra))
}

/// Tries to parse a reference-style link (`[text][label]`, `[text][]`, or
/// shortcut `[text]`) at `rest`.
pub(super) fn try_reference_link(
    rest: &str,
    scope: &Scope,
    placeholders: bool,
) -> Option<(Fragment, usize)> {
    let (inner, label, suffix, used) = reference_parts(rest)?;
    let children = parse_span(inner, false, scope, placeholders);
    Some((
        Fragment::new(
            Node::LinkReference {
                label,
                suffix,
                image: false,
            },
            children,
        ),
        used,
    ))
}

/// Tries to parse a reference-style image (`![alt][label]`, `![alt][]`, or
/// shortcut `![alt]`) at `rest` (which starts with `![`).
pub(super) fn try_reference_image(
    rest: &str,
    scope: &Scope,
    placeholders: bool,
) -> Option<(Fragment, usize)> {
    if !rest.starts_with("![") {
        return None;
    }
    let (inner, label, suffix, used) = reference_parts(&rest[1..])?;
    let children = parse_span(inner, false, scope, placeholders);
    Some((
        Fragment::new(
            Node::LinkReference {
                label,
                suffix,
                image: true,
            },
            children,
        ),
        1 + used,
    ))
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
                if let Some(next) = char_at(input, i + 1)
                    && next.is_ascii_punctuation()
                {
                    i += 1 + next.len_utf8();
                    continue;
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
