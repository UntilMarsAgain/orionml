//! Natural block expander.
//!
//! A natural block carries inline markup (future inline call syntax
//! `::name[...]{...}`, emphasis, links, ...), so its expansion is a
//! markup-parsing job of its own; it is not designed yet.

use crate::syntax::ast::Node;

use super::context::ExpandContext;

/// Natural block expander: expands a natural block one level.
///
/// TODO: natural block expansion is not designed yet.
pub(super) fn expand_natural(_ctx: &ExpandContext) -> Vec<Node> {
    todo!()
}
