//! `::problem`: the diagnostic meta-block.

use crate::expand::ExpandContext;
use crate::syntax::ast::ExpansionShape;

use super::args::{self, call_parts};

pub(super) fn expand_problem(ctx: &ExpandContext) -> Vec<crate::syntax::ast::Fragment> {
    let Some((header, body, expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    let result = (|| -> Result<Vec<crate::syntax::ast::Fragment>, String> {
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
        let reason = why.filter(|value| !value.trim().is_empty()).or_else(|| {
            if expected == ExpansionShape::Inline && !body.is_empty() {
                Some(body.to_string())
            } else {
                None
            }
        });
        let message = reason
            .or_else(|| name.filter(|value| !value.trim().is_empty()))
            .unwrap_or_else(|| "problem".to_string());
        Ok(args::error_fragments(message))
    })();
    result.unwrap_or_else(args::error_fragments)
}
