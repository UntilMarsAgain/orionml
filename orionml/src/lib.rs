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
//! - [`expand`]: breadth-first expansion of the syntax tree, including the
//!   expander registry ([`expand::registry`]);
//! - [`parser`]: the pipeline driver ([`Parser`]), holding the expander
//!   registry and depth limit;
//! - [`render`]: HTML rendering of the expanded tree;
//! - [`template`]: implementations of the built-in call templates
//!   (meta-blocks).
//!
//! Nodes carry their own content, so expansion is content-driven; the
//! [`source::lines`] module is an auxiliary tool (line-oriented recognition
//! and diagnostics), not the unit of storage.
//!
//! The stages are wired together by [`parse`] (a shorthand for a default
//! [`Parser`]); HTML rendering is a separate stage (see
//! [`render::render_html`]).

pub mod assets;
pub mod env;
pub mod expand;
pub mod parser;
pub mod render;
pub mod sanitize;
pub mod source;
pub mod syntax;
pub mod template;
mod url;

pub use crate::env::{BuildMode, EnvSnapshot};
pub use crate::expand::registry::{HostCall, HostExpander};
pub use crate::parser::Parser;
pub use crate::render::{
    Asset, AssetKind, AssetMode, AssetPolicy, AssetUse, DeferredAsset, Features, Heading, Problems,
    Rendered,
};
pub use crate::template::pages::{TemplatePage, TemplatePages, TemplateSource};

use crate::syntax::tree::Tree;

/// The library version, embedded in generated resource markup.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Runs the pipeline from source text up to (but not including) HTML
/// rendering, using a default [`Parser`]:
///
/// 1. Preprocess the source (replace NUL, normalize line endings);
/// 2. Build the syntax tree: a root node, with the whole cleaned text
///    carried underneath it as a single unsegmented document node;
/// 3. Expand the tree breadth-first until the queue is empty.
///
/// Returns the expanded syntax tree. Use [`Parser`] directly to register
/// custom expanders or change the depth limit.
pub fn parse(source: &str) -> Tree {
    Parser::new().parse(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::syntax::ast::{DiagnosticKind, Node};

    #[test]
    fn parse_reports_unregistered_templates_as_diagnostics() {
        let tree = parse("::missing:\n");
        let children: Vec<&Node> = tree
            .root
            .children(&tree.arena)
            .map(|id| tree.arena.get(id).expect("node exists").get())
            .collect();
        assert_eq!(
            children,
            vec![&Node::Diagnostic {
                kind: DiagnosticKind::Unknown,
                name: Some("missing".to_string()),
                params: Vec::new(),
                why: String::new(),
                content: Some("::missing:\n".to_string()),
            }]
        );
    }
}
