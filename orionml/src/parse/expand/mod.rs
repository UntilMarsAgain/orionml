//! Step 2 of parsing: recursive expansion (stage 5).
//!
//! Expansion is an unbounded rewriting process: nodes are popped from a
//! queue, parsed into subtrees, and any newly generated unexpanded nodes
//! are pushed back onto the queue. The loop runs until the queue is empty,
//! at which point the tree is fully expanded and ready for HTML translation.

use crate::ast::Tree;

/// Expand the tree until the unexpanded queue is empty.
///
/// Algorithm:
///
/// 1. Pop the first element from the queue.
/// 2. Dispatch a parser based on the node's type marker.
/// 3. The parser produces a subtree that replaces the original node.
/// 4. Any newly generated unexpanded nodes are pushed onto the queue.
/// 5. Repeat until the queue is empty.
///
/// TODO(stage-5): implement parser dispatch and subtree replacement.
pub fn expand(tree: &mut Tree) {
    while let Some(node_id) = tree.queue.pop_front() {
        // TODO(stage-5): use `node_id`'s kind marker to dispatch the right
        // parser, replace the node with the parser's subtree, and enqueue
        // any newly generated unexpanded nodes.
        let _ = node_id;
        todo!("stage 5: parser dispatch and subtree replacement");
    }
}
