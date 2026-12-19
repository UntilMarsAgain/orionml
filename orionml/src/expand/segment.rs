//! Document segmentation: the state machine that splits a document into
//! blocks. One pass over the lines of the document content, producing
//! blocks in source order; see [`segment`] for the rules.

use crate::syntax::ast::{BlockKind, ExpansionShape, Node};
use crate::syntax::call::{parse_header_with_placeholders, CallHeader};

/// The segmentation state machine: one pass over the lines of `content`,
/// producing blocks in source order.
///
/// # Segmentation rules
///
/// - A **blank line** is a line without any visible character (a line of
///   only spaces/tabs counts). Blank lines separate blocks and never
///   produce a node of their own;
/// - A maximal run of non-blank lines forms one **natural block**
///   ([`BlockKind::Natural`]);
/// - A **call block** ([`BlockKind::Call`]) starts at a call header line
///   (see [`parse_header_with_placeholders`]): its first non-whitespace characters are `::`
///   and it ends with `:` (with no whitespace before it). The number of
///   leading whitespace characters on that line is the block's base
///   indentation; every following line indented *strictly* deeper than the
///   base belongs to the call block. A line starting with `::` that is not
///   a valid header is an ordinary natural line;
/// - A call block interrupts a natural run regardless of blank lines;
/// - Blank lines *inside* a call block belong to it only if a later
///   content line still qualifies (indentation > base). Blank lines
///   followed by a non-qualifying content line -- or by the end of the
///   document -- do not belong to it.
///
/// The header line is parsed once, when the block opens, and the parsed
/// header is stored in the block's [`BlockKind::Call`].
///
/// The content is preprocessed (LF-only), so every line except possibly
/// the last ends with `\n`; `split_inclusive` keeps the terminators, so
/// byte offsets stay exact.
#[cfg(test)]
pub(super) fn segment(content: &str) -> Vec<Node> {
    segment_with_placeholders(content, true)
}

/// Like [`segment`], with placeholder recognition in call header argument
/// values optionally disabled (used for resolved value source).
pub(super) fn segment_with_placeholders(content: &str, placeholders: bool) -> Vec<Node> {
    let mut blocks: Vec<Node> = Vec::new();

    // Byte span of the current natural run, if any: `(start, end)`, where
    // `end` is just past the last non-blank line of the run. Blank lines
    // are separators only: they extend nothing and join no block.
    let mut natural: Option<(usize, usize)> = None;

    // An open call block: `(start, base_indent, end, header)`.
    //
    // `start` is the byte offset of the header line, `base_indent` its
    // leading whitespace count, `end` the byte offset just past the last
    // line *committed* to the block -- the header line itself, extended by
    // every qualifying content line -- and `header` the header parsed when
    // the block opened. Blank lines join the block implicitly: they are
    // covered when a later qualifying line pushes `end` past them, and
    // fall off when none does.
    let mut call: Option<(usize, usize, usize, CallHeader)> = None;

    let mut offset = 0usize;
    for line in content.split_inclusive('\n') {
        let text = line.strip_suffix('\n').unwrap_or(line);
        let line_end = offset + line.len();
        let blank = text.trim().is_empty();
        let indent = indent_width(text);

        // `take` moves the open call block's header out so it can be kept
        // (still open) or moved into the finished block node.
        match call.take() {
            // Inside a call block.
            Some((start, base, end, header)) => {
                if blank {
                    // Tentatively inside: committed only if a later
                    // content line qualifies.
                    call = Some((start, base, end, header));
                } else if indent > base {
                    // Qualifying content line: extends the block, and
                    // with it any blank lines before it.
                    call = Some((start, base, line_end, header));
                } else {
                    // Non-qualifying content line: the call block ends
                    // here; blank lines between `end` and this line do
                    // not belong to it. This line starts something new.
                    blocks.push(Node::UnexpandedBlock {
                        kind: BlockKind::Call(header),
                        content: content[start..end].to_string(),
                        expected: ExpansionShape::Block,
                    });
                    if let Some(header) = parse_header_with_placeholders(text, placeholders) {
                        call = Some((offset, indent, line_end, header));
                    } else {
                        natural = Some((offset, line_end));
                    }
                }
            }
            // Between blocks.
            None => {
                if blank {
                    // Pure separator: closes any open natural run, and
                    // produces no node itself.
                    close_natural_run(&mut blocks, &mut natural, content);
                } else if let Some(header) = parse_header_with_placeholders(text, placeholders) {
                    // A call block interrupts any open natural run,
                    // regardless of blank lines.
                    close_natural_run(&mut blocks, &mut natural, content);
                    call = Some((offset, indent, line_end, header));
                } else {
                    // Natural content line: starts or continues the run.
                    match natural {
                        Some((start, _)) => natural = Some((start, line_end)),
                        None => natural = Some((offset, line_end)),
                    }
                }
            }
        }

        offset = line_end;
    }

    // End of content: flush whatever is still open. Trailing blank lines
    // produce nothing.
    if let Some((start, _, end, header)) = call {
        blocks.push(Node::UnexpandedBlock {
            kind: BlockKind::Call(header),
            content: content[start..end].to_string(),
            expected: ExpansionShape::Block,
        });
    }
    close_natural_run(&mut blocks, &mut natural, content);

    blocks
}

/// Ends the current natural run, if any, by pushing it as a natural
/// block.
///
/// Both blank lines and call headers end a run, so the two cases (and
/// the end-of-content flush) share this helper.
fn close_natural_run(blocks: &mut Vec<Node>, natural: &mut Option<(usize, usize)>, content: &str) {
    if let Some((start, end)) = natural.take() {
        blocks.push(Node::UnexpandedBlock {
            kind: BlockKind::Natural,
            content: content[start..end].to_string(),
            expected: ExpansionShape::Block,
        });
    }
}

/// The indentation width of a line: the number of leading whitespace
/// characters.
fn indent_width(text: &str) -> usize {
    text.chars().take_while(|c| c.is_whitespace()).count()
}

#[cfg(test)]
mod test;
