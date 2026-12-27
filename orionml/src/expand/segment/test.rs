use super::*;

use crate::syntax::call::CallArg;
use crate::syntax::scope::Value;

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
            Node::UnexpandedBlock {
                kind,
                content,
                expected,
            } => {
                assert_eq!(expected, ExpansionShape::Block);
                let kind = match kind {
                    BlockKind::Natural => Kind::Natural,
                    BlockKind::Call(_) | BlockKind::Invocation { .. } => Kind::Call,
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
        expected,
    } = &blocks[0]
    else {
        panic!("expected a call block");
    };
    assert_eq!(*expected, ExpansionShape::Block);
    assert_eq!(header.name, "name");
    assert_eq!(
        header.args,
        vec![
            CallArg {
                key: "key1".to_string(),
                value: Some(Value::text("value1")),
            },
            CallArg {
                key: "key 2".to_string(),
                value: Some(Value::text("value 2")),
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
            value: Some(Value::text("value")),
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
