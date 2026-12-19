//! Built-in call template implementations ("meta-blocks").
//!
//! Call blocks (`::name`, optionally with an indented body) invoke
//! templates during expansion. The block expander ([`crate::expand`])
//! dispatches call blocks by template name through an
//! [`ExpanderRegistry`].
//!
//! The built-in templates are called meta-blocks. `register_meta_blocks`
//! registers them when a registry is created, so external registrations
//! can override a meta-block by registering the same name afterwards.
//!
//! Currently the only meta-block is `::error`: it takes an optional
//! `message=...` argument and emits an error node carrying that message
//! and the block's source. Unregistered template names are routed through
//! `::error` with a generated message. The error node is marked inline when
//! the call expected an inline result.

use crate::expand::registry::ExpanderRegistry;
use crate::expand::ExpandContext;
use crate::syntax::ast::{BlockKind, ExpansionShape, Node};

/// Registers the built-in meta-blocks in `registry`.
///
/// Called first when an [`ExpanderRegistry`] is created: meta-blocks are in
/// the registry before any external registration, so external callers can
/// override them by registering the same name.
pub(crate) fn register_meta_blocks(registry: &mut ExpanderRegistry) {
    registry.register("error", expand_error);
}

/// The `::error` meta-block expander.
///
/// Emits an [`Node::Error`] whose message is the block's optional
/// `message` argument (the first one, if repeated), whose content is the
/// block's source text, and whose `inline` flag follows the block's
/// expected shape.
fn expand_error(ctx: &ExpandContext) -> Vec<Node> {
    let Some(Node::UnexpandedBlock {
        kind,
        content,
        expected,
    }) = ctx.arena.get(ctx.id).map(|n| n.get())
    else {
        return Vec::new();
    };

    let inline = matches!(expected, ExpansionShape::Inline);
    let message = match kind {
        BlockKind::Call(header) => match header.arg_value("message") {
            Some(value) => match value.resolve(&ctx.env.scope) {
                Ok(message) => Some(message),
                Err(error) => {
                    return vec![Node::Error {
                        message: Some(error),
                        content: content.clone(),
                        inline,
                    }];
                }
            },
            None => None,
        },
        BlockKind::Natural => None,
    };

    vec![Node::Error {
        message,
        content: content.clone(),
        inline,
    }]
}
