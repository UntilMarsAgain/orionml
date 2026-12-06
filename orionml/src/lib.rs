//! OrionML: Orion Markup Language.
//!
//! The pipeline has two phases:
//!
//! **Parsing** (source text -> fully expanded AST), see [`parse`]:
//!
//! - **Document splitting** ([`parse::split`], stages 1-4): preprocess
//!   (strip a leading BOM, replace NUL with U+FFFD, unify line endings
//!   to LF), line split (1-based line numbers), block split (group lines
//!   into classified blocks), and AST build (blocks become top-level
//!   nodes and are queued for expansion).
//! - **Recursive expansion** ([`parse::expand`], stage 5): queue-driven
//!   loop — pop a node, call the expander recorded on it, which produces
//!   the node's subtree and returns newly generated to-be-expanded nodes
//!   plus collected errors; repeat until the queue is empty.
//! - **Post-processing** ([`parse::postprocess`], stage 6): finalize the
//!   expanded tree before rendering.
//!
//! **Rendering** (AST -> output), see [`html`]:
//!
//! - **HTML translation** (stage 7): translate the fully expanded tree
//!   to HTML.

pub mod ast;
pub mod html;
pub mod parse;

pub use ast::{AstNode, BlockKind, Expander, ExpanderCtx, ParseError, Requirement, Tree};

/// Run the full pipeline: raw source text -> HTML.
pub fn render(source: &str) -> String {
    // Parsing: document splitting + recursive expansion.
    let tree = parse::parse(source);
    // Rendering: translate the expanded tree to HTML.
    html::to_html(&tree)
}
