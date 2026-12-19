//! OrionML (Orion Markup Language)
//!
//! A markup language that combines the strengths of Markdown and WikiText.
//!
//! Parsing pipeline:
//!
//! ```text
//! source text -> preprocessing            (source::preprocess)
//!              -> build syntax tree       (syntax::tree)
//!              -> BFS expansion           (expand)
//!              -> render HTML             (render)
//! ```
//!
//! Module layout:
//!
//! - [`source`]: source text handling -- preprocessing and the auxiliary
//!   line tool;
//! - [`syntax`]: the syntax tree -- node payloads ([`syntax::ast`]) and the
//!   arena container ([`syntax::tree`]);
//! - [`expand`]: breadth-first expansion of the syntax tree;
//! - [`render`]: HTML rendering of the expanded tree;
//! - [`template`]: implementations of the built-in call templates.
//!
//! Nodes carry their own content, so expansion is content-driven; the
//! [`source::lines`] module is an auxiliary tool (line-oriented recognition
//! and diagnostics), not the unit of storage.
//!
//! The stages are wired together by [`parse`]; HTML rendering is a separate
//! stage (see [`render::render_html`]) and is left for later.

pub mod expand;
pub mod render;
pub mod source;
pub mod syntax;
pub mod template;

use crate::syntax::tree::Tree;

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
    let cleaned = crate::source::preprocess::preprocess(source);

    // 2. Build the syntax tree: the document node takes ownership of the
    //    whole cleaned text.
    let mut tree = Tree::build(cleaned);

    // 3. BFS expansion.
    expand::expand(&mut tree);

    tree
}
