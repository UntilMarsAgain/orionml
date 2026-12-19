//! Syntax tree container and construction.

use indextree::{Arena, NodeId};

use crate::ast::Node;

/// The syntax tree: an `indextree` arena plus its entry points.
pub struct Tree {
    /// The arena holding all nodes of the tree.
    pub arena: Arena<Node>,
    /// The root node of the tree (structural entry point).
    pub root: NodeId,
    /// The unsegmented document node representing the whole source
    /// document; it is the seed of the expansion queue.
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
