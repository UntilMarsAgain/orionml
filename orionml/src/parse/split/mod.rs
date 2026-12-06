//! Step 1 of parsing: document splitting.
//!
//! Turns raw source text into a seeded parse tree:
//!
//! 1. [`preprocess`] — normalize the raw text (BOM, NUL, line endings).
//! 2. [`lines`] — split into 1-based numbered lines.
//! 3. [`blocks`] — group lines into classified blocks.
//! 4. [`split_document`] (this module) — build the AST: every block
//!    becomes a top-level node and is queued for expansion.

pub mod blocks;
pub mod lines;
pub mod preprocess;

use crate::ast::Tree;
use blocks::Block;

/// Split raw source text into a seeded AST.
///
/// The returned tree's queue contains every top-level block node, ready
/// for recursive expansion (step 2).
pub fn split_document(source: &str) -> Tree {
    // Stage 1: preprocessing.
    let text = preprocess::preprocess(source);
    // Stage 2: line splitting with 1-based line numbers.
    let lines = lines::split_lines(&text);
    // Stage 3: block splitting and classification.
    let blocks = blocks::split_blocks(&lines);
    // Stage 4: AST construction.
    build_ast(blocks)
}

/// Stage 4: build the initial AST.
///
/// Each block becomes a top-level node of the arena, and every node is
/// pushed onto the unexpanded queue.
///
/// TODO(stage-4): implement AST construction from blocks.
fn build_ast(_blocks: Vec<Block>) -> Tree {
    todo!("stage 4: AST construction")
}
