//! Document segmentation: the state machine that splits a document into
//! blocks. One pass over the lines of the document content, producing
//! blocks in source order; see [`segment`] for the rules.

use crate::syntax::ast::{BlockKind, Node};
use crate::syntax::call::{parse_header, CallHeader};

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
///   (see [`parse_header`]): its first non-whitespace characters are `::`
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
pub(super) fn segment(content: &str) -> Vec<Node> {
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
                    });
                    if let Some(header) = parse_header(text) {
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
                } else if let Some(header) = parse_header(text) {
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

/// The indentation width of a line: the number of leading whitespace
/// characters.
fn indent_width(text: &str) -> usize {
    text.chars().take_while(|c| c.is_whitespace()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::syntax::call::CallArg;

    /// Simplified kind label for segmentation assertions; the parsed
    /// header payload is checked in dedicated tests.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Natural,
        Call,
    }

    use Kind::{Call, Natural};

    /// Runs segmentation and extracts `(kind, content)` pairs.
    fn seg(content: &str) -> Vec<(Kind, String)> {
        segment(content)
            .into_iter()
            .map(|node| match node {
                Node::UnexpandedBlock { kind, content } => {
                    let kind = match kind {
                        BlockKind::Natural => Kind::Natural,
                        BlockKind::Call(_) => Kind::Call,
                    };
                    (kind, content)
                }
                other => panic!("segmentation produced a non-block node: {other:?}"),
            })
            .collect()
    }

    /// Asserts that `content` segments into exactly the expected blocks.
    fn assert_segments(content: &str, expected: &[(Kind, &str)]) {
        let expected: Vec<(Kind, String)> = expected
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
            "::template:\n    body line\n",
            &[(Call, "::template:\n    body line\n")],
        );
    }

    #[test]
    fn mixed_natural_and_call_blocks() {
        assert_segments(
            "para one\n\n::template:\n    body line\nmore para\n",
            &[
                (Natural, "para one\n"),
                (Call, "::template:\n    body line\n"),
                (Natural, "more para\n"),
            ],
        );
    }

    #[test]
    fn call_block_interrupts_natural_run_without_blank_line() {
        assert_segments(
            "text\n::t:\n    b\n",
            &[(Natural, "text\n"), (Call, "::t:\n    b\n")],
        );
    }

    #[test]
    fn blank_line_between_blocks_is_a_pure_separator() {
        assert_segments(
            "::t:\n    b\n\nplain\n",
            &[(Call, "::t:\n    b\n"), (Natural, "plain\n")],
        );
    }

    #[test]
    fn trailing_blank_lines_after_call_block_do_not_belong_to_it() {
        assert_segments(
            "::t:\n    b\n\n\n::t2:\n",
            &[(Call, "::t:\n    b\n"), (Call, "::t2:\n")],
        );
    }

    #[test]
    fn blank_lines_inside_call_block_join_when_next_line_qualifies() {
        assert_segments(
            "::t:\n    b1\n\n    b2\nend\n",
            &[(Call, "::t:\n    b1\n\n    b2\n"), (Natural, "end\n")],
        );
    }

    #[test]
    fn blank_lines_inside_call_block_drop_when_next_line_does_not_qualify() {
        assert_segments(
            "::t:\n    b1\n\nplain\n",
            &[(Call, "::t:\n    b1\n"), (Natural, "plain\n")],
        );
    }

    #[test]
    fn indentation_must_be_strictly_deeper() {
        assert_segments(
            "  ::t:\n   deeper\n  not deeper\n",
            &[(Call, "  ::t:\n   deeper\n"), (Natural, "  not deeper\n")],
        );
    }

    #[test]
    fn call_block_without_body_is_valid() {
        assert_segments(
            "x\n  ::t:\ny\n",
            &[(Natural, "x\n"), (Call, "  ::t:\n"), (Natural, "y\n")],
        );
    }

    #[test]
    fn header_only_call_block_at_document_end() {
        assert_segments("::t:\n", &[(Call, "::t:\n")]);
    }

    #[test]
    fn deeper_colon_line_belongs_to_outer_call_block() {
        assert_segments(
            "::t:\n  ::nested:\n    deeper\n",
            &[(Call, "::t:\n  ::nested:\n    deeper\n")],
        );
    }

    #[test]
    fn adjacent_header_only_call_blocks() {
        assert_segments("::a:\n::b:\n", &[(Call, "::a:\n"), (Call, "::b:\n")]);
    }

    #[test]
    fn tab_indentation_counts_as_one_character() {
        assert_segments("::t:\n\tdeep\n", &[(Call, "::t:\n\tdeep\n")]);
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
        assert_segments("a\n\n::t:\n  b", &[(Natural, "a\n"), (Call, "::t:\n  b")]);
    }

    #[test]
    fn header_with_arguments_starts_a_call_block() {
        assert_segments(
            "::name key1=value1 \"key 2\"=\"value 2\":\n  body\n",
            &[(Call, "::name key1=value1 \"key 2\"=\"value 2\":\n  body\n")],
        );
    }

    #[test]
    fn header_without_trailing_colon_is_natural() {
        assert_segments("::t\n  body\n", &[(Natural, "::t\n  body\n")]);
    }

    #[test]
    fn malformed_header_is_natural() {
        assert_segments("::t :\n", &[(Natural, "::t :\n")]);
        assert_segments("::t key=:\n", &[(Natural, "::t key=:\n")]);
        assert_segments(
            "::t \"unterminated:\n",
            &[(Natural, "::t \"unterminated:\n")],
        );
    }

    #[test]
    fn invalid_header_line_does_not_interrupt_a_natural_run() {
        assert_segments("a\n::t\nb\n", &[(Natural, "a\n::t\nb\n")]);
    }

    #[test]
    fn call_block_carries_the_parsed_header() {
        let blocks = segment("::name key1=value1 \"key 2\"=\"value 2\":\n  body\n");
        let Node::UnexpandedBlock {
            kind: BlockKind::Call(header),
            content,
        } = &blocks[0]
        else {
            panic!("expected a call block");
        };
        assert_eq!(header.name, "name");
        assert_eq!(
            header.args,
            vec![
                CallArg {
                    key: "key1".to_string(),
                    value: Some("value1".to_string()),
                },
                CallArg {
                    key: "key 2".to_string(),
                    value: Some("value 2".to_string()),
                },
            ]
        );
        assert_eq!(
            content,
            "::name key1=value1 \"key 2\"=\"value 2\":\n  body\n"
        );
    }

    #[test]
    fn adjacent_call_blocks_each_carry_their_own_header() {
        let blocks = segment("::a flag:\n::b key=value:\n");
        let headers: Vec<&CallHeader> = blocks
            .iter()
            .map(|node| match node {
                Node::UnexpandedBlock {
                    kind: BlockKind::Call(header),
                    ..
                } => header,
                other => panic!("expected a call block, got {other:?}"),
            })
            .collect();
        assert_eq!(headers.len(), 2);
        assert_eq!(headers[0].name, "a");
        assert_eq!(
            headers[0].args,
            vec![CallArg {
                key: "flag".to_string(),
                value: None,
            }]
        );
        assert_eq!(headers[1].name, "b");
        assert_eq!(
            headers[1].args,
            vec![CallArg {
                key: "key".to_string(),
                value: Some("value".to_string()),
            }]
        );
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
