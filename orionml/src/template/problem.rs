//! `::problem`: the diagnostic meta-block.

use crate::expand::ExpandContext;
use crate::syntax::ast::{DiagnosticKind, ExpansionShape, Fragment, Node};

use super::args::{self, call_parts};

pub(super) fn expand_problem(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    let result = (|| -> Result<Vec<Fragment>, String> {
        let mut name: Option<String> = None;
        let mut why: Option<String> = None;
        for arg in args::unique_args(header)? {
            match arg.key.as_str() {
                "name" => name = args::optional_text(ctx, arg)?,
                "why" => why = args::optional_text(ctx, arg)?,
                other => {
                    return Err(format!(
                        "`::problem` only accepts `name=` and `why=`, got `{other}`"
                    ));
                }
            }
        }
        let body = body.trim();
        let why = why
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                if expected == ExpansionShape::Inline && !body.is_empty() {
                    Some(body.to_string())
                } else {
                    None
                }
            })
            .unwrap_or_default();
        Ok(vec![Fragment::leaf(Node::Diagnostic {
            kind: DiagnosticKind::Misused,
            name,
            params: Vec::new(),
            why,
            content: None,
        })])
    })();
    result.unwrap_or_else(|message| args::error_fragments(ctx, message))
}
