//! Call block expander: dispatches call blocks through the expander
//! registry by their parsed header's template name.
//!
//! Natural blocks are expanded by the natural block expander instead;
//! unregistered template names produce an error node directly.

use super::super::ExpandContext;
use crate::syntax::ast::{BlockKind, Fragment, Node};

/// Block expander: expands a call block one level.
///
/// Call blocks dispatch on their parsed header's template name: the
/// registered expander is looked up in the context's registry and invoked,
/// with registered expanders sharing this function's signature. Unregistered
/// names produce an error node directly.
pub(crate) fn expand_block(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some(Node::UnexpandedBlock {
        kind: BlockKind::Call(header),
        content,
        expected: _,
    }) = ctx.arena.get(ctx.id).map(|n| n.get())
    else {
        return Vec::new();
    };

    match ctx.registry.lookup(&header.name) {
        Some(expander) => expander.expand(ctx),
        None => match crate::template::expand_unregistered(ctx) {
            Some(fragments) => fragments,
            None => vec![Fragment::leaf(Node::Error {
                message: Some(format!(
                    "no expander registered for template `{}`",
                    header.name
                )),
                content: content.clone(),
            })],
        },
    }
}
