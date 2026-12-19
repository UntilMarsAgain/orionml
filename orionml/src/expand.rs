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
                    // Pure separator: produces no node.
                } else if is_call_header(text) {
                    // A call block interrupts any open natural run,
                    // regardless of blank lines.
                    if let Some((start, end)) = natural.take() {
                        blocks.push(Node::UnexpandedBlock {
                            kind: BlockKind::Natural,
                            content: content[start..end].to_string(),
                        });
                    }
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
    if let Some((start, end)) = natural {
        blocks.push(Node::UnexpandedBlock {
            kind: BlockKind::Natural,
            content: content[start..end].to_string(),
        });
    }

    blocks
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
