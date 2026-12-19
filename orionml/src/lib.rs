//! OrionML (Orion Markup Language)
//!
//! A markup language that combines the strengths of Markdown and WikiText.
//!
//! Parsing pipeline:
//!
//! ```text
//! source text -> preprocessing
//!              -> build syntax tree (one document node carrying the whole text)
//!              -> BFS expansion (until the queue is empty)
//!              -> render HTML
//! ```
//!
//! Nodes carry their own content, so expansion is content-driven; the
//! `lines` module is an auxiliary tool (line-oriented recognition and
//! diagnostics), not the unit of storage.
//!
//! The stages are wired together by [`parse`]; HTML rendering is a separate
//! stage (see [`render::render_html`]) and is left for later.

pub mod ast;
pub mod expand;
pub mod lines;
pub mod preprocess;
pub mod render;
pub mod tree;

use crate::tree::Tree;

/// Runs the pipeline from source text up to (but not including) HTML
/// rendering:
///
/// 1. Preprocess the source (replace NUL, normalize line endings);
/// 2. Build the syntax tree: a root node, with the whole cleaned text
///    carried underneath it as a single unsegmented document node;
/// 3. Expand the tree breadth-first until the queue is empty.
///
/// Returns the expanded syntax tree.
pub fn parse(source: &str) -> Tree {
    // 1. Preprocessing.
    let cleaned = preprocess::preprocess(source);

    // 2. Build the syntax tree: the document node takes ownership of the
    //    whole cleaned text.
    let mut tree = Tree::build(cleaned);

    // 3. BFS expansion.
    expand::expand(&mut tree);

    tree
}
