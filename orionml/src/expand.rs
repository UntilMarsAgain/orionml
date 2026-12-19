//! Breadth-first expansion of the syntax tree.
//!
//! Design: the expansion loop owns *all* tree mutations. Expanders are pure
//! functions -- they receive a read-only context (the arena and the node
//! being expanded) and return the payloads of the nodes that replace it.
//! The loop then materializes those payloads as new nodes, splices them
//! into the tree in order, and pushes the new ids back onto the queue.
//!
//! This keeps tree manipulation confined to [`expand`] / [`expand_node`],
//! while expanders still see the whole tree read-only, so they can consult
//! ancestors, siblings, or other documents' results if they ever need to.
//!
//! Expansion is content-driven: nodes carry their own text, so expanders
//! work off the node's content and never need an external line table.
//!
//! Expansion loop (per the pipeline design):
//!
//! 1. Seed the queue with the unsegmented document node that represents the
//!    whole source (created by `Tree::build`);
//! 2. Pop a node id, look up its kind, and dispatch it to the expander for
//!    that kind;
//! 3. The expander returns the payloads of the replacement nodes;
//! 4. The loop replaces the popped node with them, in order, and pushes the
//!    new ids back onto the queue (FIFO, breadth-first);
//! 5. Repeat until the queue is empty.

use std::collections::VecDeque;

use indextree::{Arena, NodeId};

use crate::ast::{BlockKind, Node};
use crate::tree::Tree;

/// Read-only view handed to every expander.
///
/// Expanders may inspect the whole tree through `arena` but cannot mutate
/// it; all mutations happen in the expansion loop via the returned payloads.
pub struct ExpandContext<'a> {
    /// Read-only access to the whole tree.
    pub arena: &'a Arena<Node>,
    /// The node being expanded.
    pub id: NodeId,
}

/// Expands the tree breadth-first until no unexpanded nodes remain.
pub fn expand(tree: &mut Tree) {
    let mut queue: VecDeque<NodeId> = VecDeque::new();
    // The whole source starts out as a single unsegmented document node;
    // it is the seed of the queue.
    queue.push_back(tree.document);

    while let Some(id) = queue.pop_front() {
        let produced = expand_node(tree, id);
        queue.extend(produced);
    }
}

/// Expands a single node one level and splices the result into the tree.
///
/// Returns the ids of the newly created nodes (already in the tree, in
/// order), which the caller pushes back onto the queue.
fn expand_node(tree: &mut Tree, id: NodeId) -> Vec<NodeId> {
    let Some(node) = tree.arena.get(id) else {
        // The node was removed from the arena: nothing to expand.
        return Vec::new();
    };

    let ctx = ExpandContext {
        arena: &tree.arena,
        id,
    };

    // Dispatch by kind: the expander only reads the tree and returns the
    // payloads of the replacement nodes.
    let produced: Vec<Node> = match node.get() {
        Node::UnsegmentedDocument { .. } => expand_document(&ctx),
        Node::UnexpandedBlock { .. } => expand_block(&ctx),
        // The root is structural: it is never expanded itself.
        Node::Root => Vec::new(),
    };

    replace(tree, id, produced)
}

/// Replaces `id` with the produced payloads, in order, and returns the ids
/// of the newly created nodes.
///
/// Each payload becomes a new node inserted at the position of `id`; `id`
/// itself is then detached from the tree (it keeps no children -- the
/// produced nodes are its replacements, not its descendants).
fn replace(tree: &mut Tree, id: NodeId, produced: Vec<Node>) -> Vec<NodeId> {
    let mut created = Vec::with_capacity(produced.len());
    for payload in produced {
        let new_id = tree.arena.new_node(payload);
        id.insert_before(new_id, &mut tree.arena);
        created.push(new_id);
    }
    id.detach(&mut tree.arena);
    created
}

/// Document expander: segments the document into blocks.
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
fn expand_document(ctx: &ExpandContext) -> Vec<Node> {
    let Some(Node::UnsegmentedDocument { content }) = ctx.arena.get(ctx.id).map(|n| n.get()) else {
        return Vec::new();
    };

    segment(content)
}

/// The segmentation state machine: one pass over the lines of `content`,
/// producing blocks in source order.
///
/// The content is preprocessed (LF-only), so every line except possibly
/// the last ends with `\n`; `split_inclusive` keeps the terminators, so
/// byte offsets stay exact.
fn segment(content: &str) -> Vec<Node> {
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

/// Block expander: dispatches the block by its kind and expands it one
/// level.
///
/// TODO: dispatch on `BlockKind` (`Natural` / `Call`) once block
/// expansion is designed.
fn expand_block(_ctx: &ExpandContext) -> Vec<Node> {
    todo!()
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

    #[test]
    fn document_expansion_splices_blocks_under_root() {
        let mut tree = Tree::build("one\n\ntwo\n".to_string());
        // Expanding the document node one level replaces it with its blocks.
        let document = tree.document;
        let produced = expand_node(&mut tree, document);
        assert_eq!(produced.len(), 2);

        // The blocks are now the root's children, in order; the document
        // node itself has been detached.
        let children: Vec<NodeId> = tree.root.children(&tree.arena).collect();
        assert_eq!(children, produced);
        assert_eq!(
            tree.arena.get(children[0]).map(|n| n.get()),
            Some(&Node::UnexpandedBlock {
                kind: Natural,
                content: "one\n".to_string(),
            })
        );
        assert_eq!(
            tree.arena.get(children[1]).map(|n| n.get()),
            Some(&Node::UnexpandedBlock {
                kind: Natural,
                content: "two\n".to_string(),
            })
        );
    }

    #[test]
    fn replace_with_no_payloads_detaches_the_node() {
        let mut tree = Tree::build("x\n".to_string());
        let document = tree.document;
        let created = replace(&mut tree, document, Vec::new());
        assert!(created.is_empty());
        // The document was the root's only child: the root now has none.
        assert_eq!(tree.root.children(&tree.arena).count(), 0);
    }
}
