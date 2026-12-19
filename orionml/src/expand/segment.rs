//! Document segmentation: the state machine that splits a document into
//! blocks. One pass over the lines of the document content, producing
//! blocks in source order; see [`segment`] for the rules.

use crate::syntax::ast::{BlockKind, Node};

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
/// - A **call block** ([`BlockKind::Call`]) starts at a line whose first
///   non-whitespace characters are `::` (after the line's leading
///   whitespace). The number of leading whitespace characters on that
///   line is the block's base indentation; every following line indented
///   *strictly* deeper than the base belongs to the call block;
/// - A call block interrupts a natural run regardless of blank lines;
/// - Blank lines *inside* a call block belong to it only if a later
///   content line still qualifies (indentation > base). Blank lines
///   followed by a non-qualifying content line -- or by the end of the
///   document -- do not belong to it.
///
/// The content is preprocessed (LF-only), so every line except possibly
/// the last ends with `\n`; `split_inclusive` keeps the terminators, so
/// byte offsets stay exact.
pub(super) fn segment(content: &str) -> Vec<Node> {
    let mut blocks: Vec<Node> = Vec::new();

    // Byte span of the current natural run, if any: `(start, end)`, where
    // `end` is just past the last non-blank line of the run. Blank lines
    // are separators only: they extend nothing and join no block.
    let mut natural: Option<(usize, usize)> = None;

    // An open call block: `(start, base_indent, end)`.
    //
    // `start` is the byte offset of the `::` line, `base_indent` its
    // leading whitespace count, and `end` the byte offset just past the
    // last line *committed* to the block -- the `::` line itself,
    // extended by every qualifying content line. Blank lines join the
    // block implicitly: they are covered when a later qualifying line
    // pushes `end` past them, and fall off when none does.
    let mut call: Option<(usize, usize, usize)> = None;

    let mut offset = 0usize;
    for line in content.split_inclusive('\n') {
        let text = line.strip_suffix('\n').unwrap_or(line);
        let line_end = offset + line.len();
        let blank = text.trim().is_empty();
        let indent = indent_width(text);

        match call {
            // Inside a call block.
            Some((start, base, end)) => {
                if blank {
                    // Tentatively inside: committed only if a later
                    // content line qualifies.
                } else if indent > base {
                    // Qualifying content line: extends the block, and
                    // with it any blank lines before it.
                    call = Some((start, base, line_end));
                } else {
                    // Non-qualifying content line: the call block ends
                    // here; blank lines between `end` and this line do
                    // not belong to it. This line starts something new.
                    blocks.push(Node::UnexpandedBlock {
                        kind: BlockKind::Call,
                        content: content[start..end].to_string(),
                    });
                    call = None;
                    if is_call_header(text) {
                        call = Some((offset, indent, line_end));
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
                } else if is_call_header(text) {
                    // A call block interrupts any open natural run,
                    // regardless of blank lines.
                    close_natural_run(&mut blocks, &mut natural, content);
                    call = Some((offset, indent, line_end));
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
    if let Some((start, _, end)) = call {
        blocks.push(Node::UnexpandedBlock {
            kind: BlockKind::Call,
            content: content[start..end].to_string(),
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
        });
    }
}

/// Whether a line (without its terminator) is a call block header: its
/// first non-whitespace characters are `::`.
fn is_call_header(text: &str) -> bool {
    text.trim_start().starts_with("::")
}

/// The indentation width of a line: the number of leading whitespace
/// characters.
fn indent_width(text: &str) -> usize {
    text.chars().take_while(|c| c.is_whitespace()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    use BlockKind::{Call, Natural};

    /// Runs segmentation and extracts `(kind, content)` pairs.
    fn seg(content: &str) -> Vec<(BlockKind, String)> {
        segment(content)
            .into_iter()
            .map(|node| match node {
                Node::UnexpandedBlock { kind, content } => (kind, content),
                other => panic!("segmentation produced a non-block node: {other:?}"),
            })
            .collect()
    }

    /// Asserts that `content` segments into exactly the expected blocks.
    fn assert_segments(content: &str, expected: &[(BlockKind, &str)]) {
        let expected: Vec<(BlockKind, String)> = expected
            .iter()
            .map(|(kind, text)| (*kind, text.to_string()))
            .collect();
        assert_eq!(
            seg(content),
            expected,
            "unexpected segmentation of {content:?}"
        );
    }

    #[test]
    fn natural_runs_are_split_by_blank_lines() {
        assert_segments("one\n\ntwo\n", &[(Natural, "one\n"), (Natural, "two\n")]);
    }

    #[test]
    fn multi_line_natural_run_is_one_block() {
        assert_segments("one\ntwo\nthree\n", &[(Natural, "one\ntwo\nthree\n")]);
    }

    #[test]
    fn spaces_only_line_is_blank_and_splits_runs() {
        assert_segments("a\n   \nb\n", &[(Natural, "a\n"), (Natural, "b\n")]);
    }

    #[test]
    fn call_block_with_indented_body() {
        assert_segments(
            "::template\n    body line\n",
            &[(Call, "::template\n    body line\n")],
        );
    }

    #[test]
    fn mixed_natural_and_call_blocks() {
        assert_segments(
            "para one\n\n::template\n    body line\nmore para\n",
            &[
                (Natural, "para one\n"),
                (Call, "::template\n    body line\n"),
                (Natural, "more para\n"),
            ],
        );
    }

    #[test]
    fn call_block_interrupts_natural_run_without_blank_line() {
        assert_segments(
            "text\n::t\n    b\n",
            &[(Natural, "text\n"), (Call, "::t\n    b\n")],
        );
    }

    #[test]
    fn blank_line_between_blocks_is_a_pure_separator() {
        assert_segments(
            "::t\n    b\n\nplain\n",
            &[(Call, "::t\n    b\n"), (Natural, "plain\n")],
        );
    }

    #[test]
    fn trailing_blank_lines_after_call_block_do_not_belong_to_it() {
        assert_segments(
            "::t\n    b\n\n\n::t2\n",
            &[(Call, "::t\n    b\n"), (Call, "::t2\n")],
        );
    }

    #[test]
    fn blank_lines_inside_call_block_join_when_next_line_qualifies() {
        assert_segments(
            "::t\n    b1\n\n    b2\nend\n",
            &[(Call, "::t\n    b1\n\n    b2\n"), (Natural, "end\n")],
        );
    }

    #[test]
    fn blank_lines_inside_call_block_drop_when_next_line_does_not_qualify() {
        assert_segments(
            "::t\n    b1\n\nplain\n",
            &[(Call, "::t\n    b1\n"), (Natural, "plain\n")],
        );
    }

    #[test]
    fn indentation_must_be_strictly_deeper() {
        assert_segments(
            "  ::t\n   deeper\n  not deeper\n",
            &[(Call, "  ::t\n   deeper\n"), (Natural, "  not deeper\n")],
        );
    }

    #[test]
    fn call_block_without_body_is_valid() {
        assert_segments(
            "x\n  ::t\ny\n",
            &[(Natural, "x\n"), (Call, "  ::t\n"), (Natural, "y\n")],
        );
    }

    #[test]
    fn header_only_call_block_at_document_end() {
        assert_segments("::t\n", &[(Call, "::t\n")]);
    }

    #[test]
    fn deeper_colon_line_belongs_to_outer_call_block() {
        assert_segments(
            "::t\n  ::nested\n    deeper\n",
            &[(Call, "::t\n  ::nested\n    deeper\n")],
        );
    }

    #[test]
    fn adjacent_header_only_call_blocks() {
        assert_segments("::a\n::b\n", &[(Call, "::a\n"), (Call, "::b\n")]);
    }

    #[test]
    fn tab_indentation_counts_as_one_character() {
        assert_segments("::t\n\tdeep\n", &[(Call, "::t\n\tdeep\n")]);
    }

    #[test]
    fn empty_document_yields_no_blocks() {
        assert_segments("", &[]);
    }

    #[test]
    fn blank_lines_only_yield_no_blocks() {
        assert_segments("  \n\t\n", &[]);
    }

    #[test]
    fn trailing_blank_lines_after_natural_run_drop() {
        assert_segments("a\n\n  \n", &[(Natural, "a\n")]);
    }

    #[test]
    fn last_line_without_terminator() {
        assert_segments("a\n\n::t\n  b", &[(Natural, "a\n"), (Call, "::t\n  b")]);
    }

    #[test]
    fn call_header_recognition() {
        assert!(is_call_header("::foo"));
        assert!(is_call_header("  ::foo"));
        assert!(is_call_header(":::foo"));
        assert!(!is_call_header(":foo"));
        assert!(!is_call_header("x ::foo"));
        assert!(!is_call_header(""));
    }

    #[test]
    fn indent_width_counts_leading_whitespace_chars() {
        assert_eq!(indent_width(""), 0);
        assert_eq!(indent_width("x"), 0);
        assert_eq!(indent_width("   x"), 3);
        assert_eq!(indent_width("\tx"), 1);
        assert_eq!(indent_width(" \t x"), 3);
    }
}
