//! Breadth-first expansion of the syntax tree.
//!
//! Design: the expansion loop owns *all* tree mutations. Expanders are pure
//! functions -- they receive a read-only context (the arena and the node
//! being expanded) and return the payloads of the nodes that replace it.
//! The loop then materializes those payloads as new nodes, splices them
//! into the tree in order, and pushes the new ids back onto the queue.
//!
//! This keeps tree manipulation confined to [`expand`] / `expand_node`,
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
//!
//! The document expander delegates to the segmentation state machine in
//! the `segment` submodule.

use std::collections::VecDeque;

use indextree::{Arena, NodeId};

use crate::syntax::ast::Node;
use crate::syntax::tree::Tree;

mod segment;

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
/// The segmentation rules live with the state machine itself; see
/// [`segment`].
fn expand_document(ctx: &ExpandContext) -> Vec<Node> {
    let Some(Node::UnsegmentedDocument { content }) = ctx.arena.get(ctx.id).map(|n| n.get()) else {
        return Vec::new();
    };

    segment::segment(content)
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

    use crate::syntax::ast::BlockKind::Natural;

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
