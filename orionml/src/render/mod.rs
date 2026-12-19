//! HTML rendering: the last stage of the pipeline.
//!
//! Intentionally left untouched for now.

use crate::syntax::tree::Tree;

/// Renders the expanded syntax tree to HTML.
///
/// TODO: implement (traverse the tree and emit HTML).
pub fn render_html(_tree: &Tree) -> String {
    todo!()
}
