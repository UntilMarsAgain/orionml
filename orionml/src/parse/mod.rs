//! The parsing phase: source text -> fully expanded AST.
//!
//! Parsing is one big phase made of two steps:
//!
//! 1. **Document splitting** ([`split`]) — preprocess, split lines, split
//!    blocks, and build the initial AST (pipeline stages 1-4).
//! 2. **Recursive expansion** ([`expand`]) — queue-driven rewriting: pop
//!    a node, dispatch a parser by its type marker, replace the node with
//!    the parser's subtree, and enqueue any newly generated unexpanded
//!    nodes; repeat until the queue is empty (pipeline stage 5).

pub mod expand;
pub mod split;

use crate::ast::Tree;

/// Parse raw source text into a fully expanded AST.
pub fn parse(source: &str) -> Tree {
    // Step 1: split the document into a seeded tree.
    let mut tree = split::split_document(source);
    // Step 2: recursively expand until the queue is empty.
    expand::expand(&mut tree);
    tree
}
