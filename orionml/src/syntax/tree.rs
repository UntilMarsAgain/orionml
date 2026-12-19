//! Syntax tree container and construction.

use indextree::{Arena, NodeId};

use crate::syntax::ast::Node;

/// The syntax tree: an `indextree` arena plus its entry points.
pub struct Tree {
    /// The arena holding all nodes of the tree.
    pub arena: Arena<Node>,
    /// The root node of the tree (structural entry point).
    pub root: NodeId,
    /// The unsegmented document node representing the whole source
    /// document; it is the seed of the expansion queue.
    ///
    /// After [`crate::expand::expand`] runs, this node has been detached
    /// from the tree (the document node is replaced by its blocks): it
    /// remains in the arena, but post-expansion traversal starts at
    /// [`Tree::root`], whose children are the expanded blocks.
    pub document: NodeId,
}

impl Tree {
    /// Builds the initial tree:
    ///
    /// ```text
    /// Root
    /// └── UnsegmentedDocument   (the whole source, awaiting segmentation)
    /// ```
    ///
    /// Takes ownership of the preprocessed source: the document node's
    /// content is the whole text.
    pub fn build(source: String) -> Self {
        let mut arena = Arena::new();
        let root = arena.new_node(Node::Root);
        let document = arena.new_node(Node::UnsegmentedDocument { content: source });
        root.append(document, &mut arena);

        Tree {
            arena,
            root,
            document,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::ast::Node;

    #[test]
    fn build_creates_root_with_document_underneath() {
        let tree = Tree::build("hello\n".to_string());

        // The root carries the structural payload.
        assert_eq!(
            tree.arena.get(tree.root).map(|n| n.get()),
            Some(&Node::Root)
        );

        // The document is the root's only child and carries the whole source.
        let children: Vec<NodeId> = tree.root.children(&tree.arena).collect();
        assert_eq!(children, vec![tree.document]);
        assert_eq!(
            tree.arena.get(tree.document).map(|n| n.get()),
            Some(&Node::UnsegmentedDocument {
                content: "hello\n".to_string(),
            })
        );
    }
}
