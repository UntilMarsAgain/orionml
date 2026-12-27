//! Host-defined dynamic block expanders.

use crate::expand::ExpandContext;
use crate::expand::registry::{HostCall, HostExpander};
use crate::syntax::ast::{ExpansionShape, Fragment, Node};
use crate::syntax::inline::parse_inline_with_scope;

use super::args::{self, call_parts};

/// Expands a call through a host-provided [`HostExpander`].
pub(crate) fn expand_host_block(ctx: &ExpandContext, expander: &dyn HostExpander) -> Vec<Fragment> {
    let Some((header, body, expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    let mut resolved_args = Vec::with_capacity(header.args.len());
    for arg in &header.args {
        let value = match &arg.value {
            None => "on".to_string(),
            Some(_) => match args::resolve_arg(ctx, arg) {
                Ok(value) => value,
                Err(message) => return args::error_fragments(ctx, message),
            },
        };
        resolved_args.push((arg.key.clone(), value));
    }
    let call = HostCall {
        name: header.name.clone(),
        args: resolved_args,
        body: body.clone(),
        inline: expected == ExpansionShape::Inline,
    };
    match expander.expand(&call) {
        Ok(source) => {
            if expected == ExpansionShape::Inline {
                let children = parse_inline_with_scope(
                    &source,
                    &ctx.env.scope,
                    ctx.env.recognize_placeholders,
                );
                vec![Fragment::new(Node::InlineContent, children)]
            } else if source.trim().is_empty() {
                Vec::new()
            } else {
                vec![Fragment::leaf(Node::UnsegmentedDocument {
                    content: source,
                })]
            }
        }
        Err(message) => args::error_fragments_echo(ctx, message, Some(&body)),
    }
}
