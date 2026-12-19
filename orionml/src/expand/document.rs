//! Document expander: segments an unsegmented document into blocks.

use crate::syntax::ast::Node;

use super::context::ExpandContext;
use super::segment;

/// Document expander: segments the document into blocks.
///
/// The segmentation rules live with the state machine itself; see
/// [`segment`].
pub(super) fn expand_document(ctx: &ExpandContext) -> Vec<Node> {
    let Some(Node::UnsegmentedDocument { content }) = ctx.arena.get(ctx.id).map(|n| n.get()) else {
        return Vec::new();
    };

    segment::segment_with_placeholders(content, ctx.env.recognize_placeholders)
}
