//! Delimiter pairing for `*` (emphasis / strong) and `~` (strikethrough),
//! plus the punctuation helper used for flanking checks.
//!
//! Follows the CommonMark delimiter-run rules: `*` can pair one or two
//! markers (em / strong), `~` pairs exactly two markers (strikethrough);
//! pairing respects flanking, the "rule of three" for runs that can both
//! open and close, and the nearest valid opener.

use unicode_general_category::get_general_category;
use unicode_general_category::GeneralCategory::*;

use crate::syntax::ast::{Fragment, Node};

/// One item in the inline token stream before delimiter pairing has finished.
pub(super) enum InlineItem {
    /// A finished fragment.
    Node(Fragment),
    /// An unresolved delimiter run.
    Delim(Delimiter),
}

/// A run of marker characters that may open and/or close emphasis.
#[derive(Debug, Clone, Copy)]
pub(super) struct Delimiter {
    /// The marker character (`*` or `~`).
    marker: char,
    /// Original length of the run (used by the rule of three).
    length: usize,
    /// How many markers of this run are still unpaired.
    remaining: usize,
    /// Whether this run can open emphasis.
    open: bool,
    /// Whether this run can close emphasis.
    close: bool,
}

impl Delimiter {
    /// Creates a delimiter run with all markers unpaired.
    pub(super) fn new(marker: char, length: usize, open: bool, close: bool) -> Self {
        Self {
            marker,
            length,
            remaining: length,
            open,
            close,
        }
    }
}

/// Whether a character counts as punctuation for flanking checks.
fn is_punctuation(ch: char) -> bool {
    ch.is_ascii_punctuation()
        || matches!(
            get_general_category(ch),
            ConnectorPunctuation
                | DashPunctuation
                | OpenPunctuation
                | ClosePunctuation
                | InitialPunctuation
                | FinalPunctuation
                | OtherPunctuation
        )
}

/// Scans the flanking of a delimiter run: returns `(can_open, can_close)`.
///
/// Both `*` and `~` in this dialect can split words, so a left-flanking run
/// can open and a right-flanking run can close (without the extra `_`-style
/// restrictions).
pub(super) fn scan_flanking(text: &str, start: usize, len: usize, _marker: char) -> (bool, bool) {
    let last = text[..start].chars().next_back().unwrap_or(' ');
    let next = text[start + len..].chars().next().unwrap_or(' ');
    let last_punct = is_punctuation(last);
    let next_punct = is_punctuation(next);
    let last_whitespace = last.is_whitespace();
    let next_whitespace = next.is_whitespace();

    let left_flanking = if next_whitespace {
        false
    } else if next_punct {
        last_whitespace || last_punct
    } else {
        true
    };

    let right_flanking = if last_whitespace {
        false
    } else if last_punct {
        next_whitespace || next_punct
    } else {
        true
    };

    (left_flanking, right_flanking)
}

/// The number of markers to pair between an opener and a closer, if any.
fn pair_length(marker: char, opener: usize, closer: usize) -> Option<usize> {
    match marker {
        '*' => {
            if opener >= 2 && closer >= 2 {
                Some(2)
            } else if opener >= 1 && closer >= 1 {
                Some(1)
            } else {
                None
            }
        }
        '~' => (opener >= 2 && closer >= 2).then_some(2),
        _ => None,
    }
}

/// Whether pairing this opener and closer violates the rule of three.
fn odd_match(opener: &Delimiter, closer: &Delimiter) -> bool {
    (opener.close || closer.open)
        && (opener.length + closer.length).is_multiple_of(3)
        && (!opener.length.is_multiple_of(3) || !closer.length.is_multiple_of(3))
}

/// Registers a new delimiter run, pairing it with earlier openers if it can
/// close; returns the unpaired remainder of the closing run, if any.
pub(super) fn push_delimiter(
    items: &mut Vec<InlineItem>,
    mut closer: Delimiter,
) -> Option<Delimiter> {
    if closer.close {
        let mut search_end = items.len();
        while closer.remaining > 0 {
            let Some(idx) = (0..search_end).rev().find(|&i| match &items[i] {
                InlineItem::Delim(opener) => {
                    opener.open
                        && opener.marker == closer.marker
                        && opener.remaining > 0
                        && !odd_match(opener, &closer)
                }
                InlineItem::Node(_) => false,
            }) else {
                break;
            };

            loop {
                if closer.remaining == 0 {
                    break;
                }
                let next_pair = match &items[idx] {
                    InlineItem::Delim(opener) => {
                        if opener.remaining == 0 {
                            None
                        } else {
                            pair_length(opener.marker, opener.remaining, closer.remaining)
                        }
                    }
                    InlineItem::Node(_) => None,
                };
                let Some(use_len) = next_pair else {
                    break;
                };
                let marker = match &items[idx] {
                    InlineItem::Delim(opener) => opener.marker,
                    InlineItem::Node(_) => unreachable!("checked above"),
                };
                let opener_done = {
                    let InlineItem::Delim(opener) = &mut items[idx] else {
                        unreachable!("checked above");
                    };
                    opener.remaining -= use_len;
                    opener.remaining == 0
                };
                closer.remaining -= use_len;

                let children_items = items.split_off(idx + 1);
                if opener_done {
                    items.pop();
                }
                let children = finish_items(children_items);
                let node = match (marker, use_len) {
                    ('*', 1) => Node::Emphasis,
                    ('*', 2) => Node::Strong,
                    ('~', 2) => Node::Strikethrough,
                    _ => unreachable!("unsupported delimiter pair"),
                };
                items.push(InlineItem::Node(Fragment::new(node, children)));
                if opener_done {
                    break;
                }
            }
            search_end = idx;
        }
    }

    (closer.remaining > 0).then_some(closer)
}

/// Converts the remaining items into fragments: unresolved delimiters become
/// text, and adjacent text fragments are merged.
pub(super) fn finish_items(items: Vec<InlineItem>) -> Vec<Fragment> {
    let mut out: Vec<Fragment> = Vec::new();
    for item in items {
        match item {
            InlineItem::Node(fragment) => push_merged(&mut out, fragment),
            InlineItem::Delim(delimiter) => {
                if delimiter.remaining > 0 {
                    let content = delimiter.marker.to_string().repeat(delimiter.remaining);
                    push_merged(&mut out, Fragment::leaf(Node::Text { content }));
                }
            }
        }
    }
    out
}

/// Pushes a fragment, merging it into the previous text fragment when both
/// are plain text.
fn push_merged(out: &mut Vec<Fragment>, fragment: Fragment) {
    if let Node::Text { content } = &fragment.node {
        if content.is_empty() {
            return;
        }
        if let Some(last) = out.last_mut() {
            if let Node::Text { content: previous } = &mut last.node {
                if last.children.is_empty() && fragment.children.is_empty() {
                    previous.push_str(content);
                    return;
                }
            }
        }
    }
    out.push(fragment);
}
