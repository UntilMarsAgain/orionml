//! Step 2 of parsing: recursive expansion (stage 5).
//!
//! Expansion is an unbounded rewriting process: nodes are popped from a
//! queue, expanded by the expander recorded on the node, and the newly
//! generated to-be-expanded nodes the expander returns are pushed back
//! onto the queue. Errors collected by expanders are accumulated and
//! returned. The loop runs until the queue is empty, at which point the
//! tree is fully expanded and ready for post-processing.

use crate::ast::{BlockKind, ExpanderCtx, ParseError, Tree};

/// Expand the tree until the unexpanded queue is empty.
///
/// Algorithm:
///
/// 1. Pop the first element from the queue.
/// 2. Read the expander recorded on the node (to-be-expanded nodes carry
///    it as part of their kind).
/// 3. Call the expander with a scoped handle: it produces the node's
///    subtree and returns the ids of newly generated to-be-expanded nodes
///    plus the errors it collected.
/// 4. Enqueue the returned nodes and accumulate the errors.
/// 5. Repeat until the queue is empty, then return all collected errors.
pub fn expand(tree: &mut Tree) -> Vec<ParseError> {
    let mut errors = Vec::new();
    while let Some(node_id) = tree.queue.pop_front() {
        // Nodes that are not to-be-expanded carry no expander; they should
        // never be queued, so skipping them keeps the loop total.
        if let Some(BlockKind::Unexpanded { expander, .. }) =
            tree.arena.get(node_id).map(|node| node.get().kind)
        {
            let (new_nodes, node_errors) = {
                let mut ctx = ExpanderCtx::new(&mut tree.arena, node_id);
                expander(&mut ctx)
            };
            tree.queue.extend(new_nodes);
            errors.extend(node_errors);
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use indextree::NodeId;

    use super::*;
    use crate::ast::{AstNode, Requirement};

    fn node(kind: BlockKind, text: &str) -> AstNode {
        AstNode {
            kind,
            first_line: 1,
            last_line: 1,
            text: text.to_string(),
        }
    }

    fn noop_expander(_ctx: &mut ExpanderCtx<'_>) -> (Vec<NodeId>, Vec<ParseError>) {
        (Vec::new(), Vec::new())
    }

    #[test]
    fn expands_queued_node_and_drains_queue() {
        let mut tree = Tree::new();
        let id = tree.arena.new_node(node(
            BlockKind::Unexpanded {
                expander: noop_expander,
                requirement: Requirement::Block,
            },
            "hello",
        ));
        // Structural nodes carry no expander and are skipped if queued.
        let structural = tree.arena.new_node(node(BlockKind::Division, "div"));
        tree.queue.push_back(id);
        tree.queue.push_back(structural);

        let errors = expand(&mut tree);

        assert!(errors.is_empty());
        assert!(tree.queue.is_empty());
        assert!(tree.arena.get(id).is_some());
    }

    #[test]
    fn enqueues_nodes_returned_by_expander() {
        fn spawner(ctx: &mut ExpanderCtx<'_>) -> (Vec<NodeId>, Vec<ParseError>) {
            assert_eq!(ctx.node().text, "parent");
            let child = ctx.append(node(BlockKind::Division, "child"));
            (vec![child], Vec::new())
        }

        let mut tree = Tree::new();
        let parent = tree.arena.new_node(node(
            BlockKind::Unexpanded {
                expander: spawner,
                requirement: Requirement::Inline,
            },
            "parent",
        ));
        tree.queue.push_back(parent);

        let errors = expand(&mut tree);

        assert!(errors.is_empty());
        assert!(tree.queue.is_empty());
        // The child was appended under the parent; being a Division it was
        // skipped when the driver popped it again.
        let children: Vec<_> = parent.children(&tree.arena).collect();
        assert_eq!(children.len(), 1);
        assert!(matches!(
            tree.arena.get(children[0]).unwrap().get().kind,
            BlockKind::Division
        ));
    }

    #[test]
    fn collects_errors_from_expanders() {
        fn complainer(_ctx: &mut ExpanderCtx<'_>) -> (Vec<NodeId>, Vec<ParseError>) {
            (
                Vec::new(),
                vec![ParseError {
                    first_line: 2,
                    last_line: 2,
                    message: "boom".to_string(),
                }],
            )
        }

        let mut tree = Tree::new();
        let id = tree.arena.new_node(node(
            BlockKind::Unexpanded {
                expander: complainer,
                requirement: Requirement::Block,
            },
            "x",
        ));
        tree.queue.push_back(id);

        let errors = expand(&mut tree);

        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].message, "boom");
        assert_eq!(errors[0].to_string(), "line 2: boom");
    }
}
