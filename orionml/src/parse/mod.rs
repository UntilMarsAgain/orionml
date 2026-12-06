//! The parsing phase: source text -> fully expanded AST.
//!
//! Parsing is one big phase made of three steps:
//!
//! 1. **Document splitting** ([`split`]) — preprocess, split lines, split
//!    blocks, and build the initial AST (pipeline stages 1-4).
//! 2. **Recursive expansion** ([`expand`]) — queue-driven rewriting: pop
//!    a node, call the expander recorded on it, enqueue the
//!    to-be-expanded nodes it returns, and collect its errors; repeat
//!    until the queue is empty (pipeline stage 5).
//! 3. **Post-processing** ([`postprocess`]) — finalize the expanded tree
//!    before rendering (pipeline stage 6).

pub mod expand;
pub mod postprocess;
pub mod split;

use crate::ast::Tree;

/// Parse raw source text into a fully expanded AST.
pub fn parse(source: &str) -> Tree {
    // Step 1: split the document into a seeded tree.
    let mut tree = split::split_document(source);
    // Step 2: recursively expand until the queue is empty.
    let errors = expand::expand(&mut tree);
    // Step 3: post-process the expanded tree.
    postprocess::postprocess(&mut tree, errors);
    tree
}
