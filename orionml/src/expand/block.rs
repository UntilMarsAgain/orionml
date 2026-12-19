//! Call block expander: dispatches call blocks through the expander
//! registry by their parsed header's template name.
//!
//! Natural blocks are expanded by the natural block expander instead;
//! unregistered template names are routed through the built-in `::error`
//! meta-block.

use crate::syntax::ast::{BlockKind, ExpansionShape, Node};
use crate::syntax::call::{CallArg, CallHeader};
use crate::syntax::scope::Value;

use super::context::ExpandContext;

/// Block expander: expands a call block one level.
///
/// Call blocks dispatch on their parsed header's template name: the
/// registered expander is looked up in the context's registry and invoked,
/// with registered expanders sharing this function's signature. Unregistered
/// names are routed through the built-in `::error` meta-block.
pub(super) fn expand_block(ctx: &ExpandContext) -> Vec<Node> {
    let Some(Node::UnexpandedBlock {
        kind: BlockKind::Call(header),
        content,
        expected,
    }) = ctx.arena.get(ctx.id).map(|n| n.get())
    else {
        return Vec::new();
    };

    match ctx.registry.lookup(&header.name) {
        Some(expander) => expander(ctx),
        None => route_unregistered_template(content, &header.name, *expected),
    }
}

/// Routes an unregistered template name through the `::error` meta-block,
/// passing a generated `message` argument that names the unknown template.
///
/// The original block content and expected shape are preserved, so the
/// error node produced next level still matches the call position.
fn route_unregistered_template(content: &str, name: &str, expected: ExpansionShape) -> Vec<Node> {
    let header = CallHeader {
        name: "error".to_string(),
        args: vec![CallArg {
            key: "message".to_string(),
            value: Some(Value::text(format!(
                "no expander registered for template `{name}`"
            ))),
        }],
    };

    vec![Node::UnexpandedBlock {
        kind: BlockKind::Call(header),
        content: content.to_string(),
        expected,
    }]
}
