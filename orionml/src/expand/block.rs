//! Block expander: dispatches unexpanded blocks by kind.
//!
//! Natural blocks go to the natural block expander; call blocks dispatch
//! through the expander registry by their parsed header's template name.
//! Unregistered names are routed through the built-in `::error`
//! meta-block.

use crate::syntax::ast::{BlockKind, Node};
use crate::syntax::call::{CallArg, CallHeader};

use super::context::ExpandContext;
use super::natural::expand_natural;

/// Block expander: dispatches an unexpanded block by its kind and expands
/// it one level.
///
/// Natural blocks go to [`expand_natural`]. Call blocks dispatch on their
/// parsed header's template name: the registered expander is looked up in
/// the context's registry and invoked, with registered expanders sharing
/// this function's signature. Unregistered names are routed through the
/// built-in `::error` meta-block.
pub(super) fn expand_block(ctx: &ExpandContext) -> Vec<Node> {
    let Some(Node::UnexpandedBlock { kind, content }) = ctx.arena.get(ctx.id).map(|n| n.get())
    else {
        return Vec::new();
    };

    match kind {
        BlockKind::Natural => expand_natural(ctx),
        BlockKind::Call(header) => match ctx.registry.lookup(&header.name) {
            Some(expander) => expander(ctx),
            None => route_unregistered_template(content, &header.name),
        },
    }
}

/// Routes an unregistered template name through the `::error` meta-block,
/// passing a generated `message` argument that names the unknown template.
///
/// The original block source is kept as the new block's content, so the
/// error node produced next level still carries it.
fn route_unregistered_template(content: &str, name: &str) -> Vec<Node> {
    let header = CallHeader {
        name: "error".to_string(),
        args: vec![CallArg {
            key: "message".to_string(),
            value: Some(format!("no expander registered for template `{name}`")),
        }],
    };

    vec![Node::UnexpandedBlock {
        kind: BlockKind::Call(header),
        content: content.to_string(),
    }]
}
