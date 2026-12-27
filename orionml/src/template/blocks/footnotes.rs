//! `::footnotes`: place the document footnote section at this position.

use crate::expand::ExpandContext;
use crate::syntax::ast::{ExpansionShape, Fragment, Node};

use super::super::args::{self, call_parts};

pub(super) fn expand_footnotes(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    if expected == ExpansionShape::Inline {
        return args::error_fragments(ctx, "`::footnotes` is only available as a block");
    }
    let result = (|| -> Result<Vec<Fragment>, String> {
        args::reject_args(header, "footnotes")?;
        if !body.trim().is_empty() {
            return Err("`::footnotes` does not take a body; write `::footnotes:`".to_string());
        }
        Ok(vec![Fragment::leaf(Node::FootnotePlaceholder)])
    })();
    result.unwrap_or_else(|message| args::error_fragments_echo(ctx, message, Some(&body)))
}
