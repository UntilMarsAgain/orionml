//! Context-sensitive inclusion blocks: `::includeonly` and `::noinclude`.
//!
//! They are transparent Markdown containers. `includeonly` emits its body
//! only while expanding inside a template page invocation; `noinclude` emits
//! it only when rendering a page directly.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};

use super::super::args::{self, call_parts};

pub(super) fn expand_includeonly(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_include(ctx, true)
}

pub(super) fn expand_noinclude(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_include(ctx, false)
}

fn expand_include(ctx: &ExpandContext, wanted: bool) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    if let Some(arg) = header.args.first() {
        return args::error_fragments(
            ctx,
            format!(
                "`::{}` does not accept parameters (got `{}`)",
                header.name, arg.key
            ),
        );
    }
    let inside_template = ctx.env.scope.in_template();
    if inside_template != wanted || body.trim().is_empty() {
        return Vec::new();
    }
    vec![Fragment::leaf(Node::UnsegmentedDocument { content: body })]
}
