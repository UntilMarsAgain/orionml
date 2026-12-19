//! The expansion engine: breadth-first loop, node dispatch and tree
//! splicing. All tree mutations happen here.

use std::collections::VecDeque;

use indextree::NodeId;

use crate::syntax::ast::Node;
use crate::syntax::tree::Tree;

use super::block::expand_block;
use super::context::ExpandContext;
use super::document::expand_document;
use super::registry::ExpanderRegistry;

/// The default maximum expansion depth.
pub const DEFAULT_MAX_DEPTH: usize = 64;

/// Expands the tree breadth-first until no unexpanded nodes remain, using
/// a fresh registry with the built-in meta-blocks and the default depth
/// limit ([`DEFAULT_MAX_DEPTH`]).
pub fn expand(tree: &mut Tree) {
    let registry = ExpanderRegistry::new();
    expand_tree(tree, &registry, DEFAULT_MAX_DEPTH);
}

/// Expands the tree breadth-first using `registry` and `max_depth`.
///
/// Each queued node carries its expansion depth: the document node starts
/// at depth 0, and every expansion produces nodes one level deeper. Nodes
/// at depth `>= max_depth` are left unexpanded.
pub(crate) fn expand_tree(tree: &mut Tree, registry: &ExpanderRegistry, max_depth: usize) {
    let mut queue: VecDeque<(NodeId, usize)> = VecDeque::new();
    // The whole source starts out as a single unsegmented document node;
    // it is the seed of the queue.
    queue.push_back((tree.document, 0));

    while let Some((id, depth)) = queue.pop_front() {
        if depth >= max_depth {
            // Depth limit reached: leave this node unexpanded.
            continue;
        }
        let produced = expand_node(tree, id, registry);
        for child in produced {
            queue.push_back((child, depth + 1));
        }
    }
}

/// Expands a single node one level and splices the result into the tree.
///
/// Returns the ids of the newly created nodes (already in the tree, in
/// order), which the caller pushes back onto the queue.
pub(super) fn expand_node(tree: &mut Tree, id: NodeId, registry: &ExpanderRegistry) -> Vec<NodeId> {
    let Some(node) = tree.arena.get(id) else {
        // The node was removed from the arena: nothing to expand.
        return Vec::new();
    };

    let ctx = ExpandContext {
        arena: &tree.arena,
        id,
        registry,
    };

    // Dispatch by kind: the expander only reads the tree and returns the
    // payloads of the replacement nodes.
    let produced: Vec<Node> = match node.get() {
        Node::UnsegmentedDocument { .. } => expand_document(&ctx),
        Node::UnexpandedBlock { .. } => expand_block(&ctx),
        // The root is structural and an error node is terminal: neither is
        // expanded or replaced, so return early to keep it in the tree.
        Node::Root | Node::Error { .. } => return Vec::new(),
    };

    replace(tree, id, produced)
}

/// Replaces `id` with the produced payloads, in order, and returns the ids
/// of the newly created nodes.
///
/// Each payload becomes a new node inserted at the position of `id`; `id`
/// itself is then detached from the tree (it keeps no children -- the
/// produced nodes are its replacements, not its descendants).
pub(super) fn replace(tree: &mut Tree, id: NodeId, produced: Vec<Node>) -> Vec<NodeId> {
    let mut created = Vec::with_capacity(produced.len());
    for payload in produced {
        let new_id = tree.arena.new_node(payload);
        id.insert_before(new_id, &mut tree.arena);
        created.push(new_id);
    }
    id.detach(&mut tree.arena);
    created
}
