//! Document expander: parses an unsegmented document into blocks.

use crate::syntax::ast::Fragment;
use crate::syntax::ast::Node;

use super::super::ExpandContext;
use super::super::segment;

/// Document expander: parses the document into block-level fragments.
///
/// The parsing rules, including the recursive Markdown block parser and
/// call-block collection, live in [`segment::parse_blocks`].
pub(crate) fn expand_document(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some(Node::UnsegmentedDocument { content }) = ctx.arena.get(ctx.id).map(|n| n.get()) else {
        return Vec::new();
    };

    segment::parse_blocks(content, ctx.env.recognize_placeholders, &ctx.env.scope)
}
