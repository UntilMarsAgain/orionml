//! Core AST vocabulary shared across the pipeline.
//!
//! The parse tree lives in an [`indextree::Arena`]: nodes are values in the
//! arena, connected by parent/child edges identified by [`NodeId`]. The
//! [`Tree`] bundles the arena with the queue of nodes still awaiting
//! expansion (stages 4-5).

use std::collections::VecDeque;
use std::fmt;

use indextree::{Arena, NodeId};

/// What a to-be-expanded position expects after expansion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    /// The position expects block-level content.
    Block,
    /// The position expects inline content.
    Inline,
}

/// The common entry point every expander implements.
///
/// An expander receives a scoped handle to the node being expanded: it
/// reads the node's source text, produces the node's subtree by appending
/// child nodes under it, and returns the ids of the newly generated
/// to-be-expanded nodes together with the errors it collected. The
/// expansion driver (stage 5) enqueues the returned nodes and gathers the
/// errors; the expander never touches the queue or the rest of the tree.
pub type Expander = fn(&mut ExpanderCtx<'_>) -> (Vec<NodeId>, Vec<ParseError>);

/// An error collected during parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// 1-based inclusive range of the source lines the error refers to.
    pub first_line: usize,
    pub last_line: usize,
    /// Human-readable description of the problem.
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.first_line == self.last_line {
            write!(f, "line {}: {}", self.first_line, self.message)
        } else {
            write!(
                f,
                "lines {}-{}: {}",
                self.first_line, self.last_line, self.message
            )
        }
    }
}

/// Scoped handle handed to an expander.
///
/// An expander may read the node being expanded and append child nodes
/// under it; it has no access to the rest of the tree, to other nodes, or
/// to the expansion queue.
pub struct ExpanderCtx<'a> {
    arena: &'a mut Arena<AstNode>,
    id: NodeId,
}

impl<'a> ExpanderCtx<'a> {
    /// Create a context scoped to `id` within `arena`.
    pub fn new(arena: &'a mut Arena<AstNode>, id: NodeId) -> Self {
        Self { arena, id }
    }

    /// The id of the node being expanded.
    pub fn id(&self) -> NodeId {
        self.id
    }

    /// Read-only view of the node being expanded.
    pub fn node(&self) -> &AstNode {
        self.arena
            .get(self.id)
            .expect("the node being expanded must exist")
            .get()
    }

    /// Create a child node under the expanded node and return its id.
    pub fn append(&mut self, node: AstNode) -> NodeId {
        self.id.append_value(node, self.arena)
    }
}

/// The kind of an AST node.
///
/// This is the type marker stored on every node; to-be-expanded nodes also
/// carry their dispatch information (expander and requirement) here, which
/// drives expansion during stage 5.
///
/// No `PartialEq`: function pointers cannot be meaningfully compared.
#[derive(Debug, Clone, Copy)]
pub enum BlockKind {
    /// Root of the document; the single top-level node of a tree.
    Document,
    /// Root of a subtree produced by expansion.
    Division,
    /// A node awaiting expansion by its recorded expander.
    Unexpanded {
        /// The expander responsible for this node.
        expander: Expander,
        /// What this position expects after expansion.
        requirement: Requirement,
    },
}

/// The payload stored for every AST node.
#[derive(Debug, Clone)]
pub struct AstNode {
    /// Type marker carried by the node; to-be-expanded nodes also carry
    /// their expander and requirement here, used during expansion
    /// (stage 5).
    pub kind: BlockKind,
    /// 1-based inclusive range of source lines this node covers.
    pub first_line: usize,
    pub last_line: usize,
    /// The node's raw source text.
    pub text: String,
}

/// The parse tree plus the queue of unexpanded nodes.
#[derive(Debug)]
pub struct Tree {
    /// The arena holding all nodes; parent/child structure via `indextree`.
    pub arena: Arena<AstNode>,
    /// Nodes awaiting expansion, in FIFO order. Stage 5 pops from the front.
    pub queue: VecDeque<NodeId>,
}

impl Tree {
    /// Create an empty tree with an empty queue.
    pub fn new() -> Self {
        Self {
            arena: Arena::new(),
            queue: VecDeque::new(),
        }
    }
}

impl Default for Tree {
    fn default() -> Self {
        Self::new()
    }
}
