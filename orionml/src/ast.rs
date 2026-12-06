//! Core AST vocabulary shared across the pipeline.
//!
//! The parse tree lives in an [`indextree::Arena`]: nodes are values in the
//! arena, connected by parent/child edges identified by [`NodeId`]. The
//! [`Tree`] bundles the arena with the queue of nodes still awaiting
//! expansion (stages 4-5).

use std::collections::VecDeque;

use indextree::{Arena, NodeId};

/// The kind of a block node.
///
/// This is the type marker produced by block classification (stage 3) and
/// stored on every node; it drives parser dispatch during expansion
/// (stage 5).
///
/// TODO(stage-3): replace `Unknown` with the real block kinds once the
/// classification rules are defined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    /// Placeholder; no real classification exists yet.
    Unknown,
}

/// The payload stored for every AST node.
#[derive(Debug, Clone)]
pub struct AstNode {
    /// Type marker carried by the node; used to dispatch the right parser
    /// during expansion (stage 5).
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
