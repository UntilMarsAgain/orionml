//! Raw-content and page-resource blocks: `code`, `mermaid`, `math`, `demo`,
//! `css`, `js` and `html`.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::call::CallHeader;

use super::super::args::{self, call_parts};

mod code;
mod preview;
mod resources;

pub(super) use code::expand_code;
pub(super) use preview::{expand_demo, expand_math, expand_mermaid};
pub(super) use resources::{expand_css, expand_html, expand_js};

fn error(
    ctx: &ExpandContext,
    _header: &CallHeader,
    message: impl Into<String>,
    body: &str,
) -> Vec<Fragment> {
    args::error_fragments_echo(ctx, message, Some(body))
}

/// Resolves a named argument exactly as written (empty strings preserved).
fn raw_named(
    ctx: &ExpandContext,
    header: &CallHeader,
    key: &str,
) -> Result<Option<String>, String> {
    match args::named_arg(header, key) {
        Some(arg) => Ok(Some(args::resolve_arg(ctx, arg)?)),
        None => Ok(None),
    }
}

fn is_on(value: Option<&str>) -> bool {
    value.is_some_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "true" | "yes" | "on" | "1"
        )
    })
}

pub(super) fn expand_ignore_heading(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        let mut class = None;
        for arg in args::unique_args(header)? {
            match arg.key.as_str() {
                "class" => class = args::optional_text(ctx, arg)?,
                other => {
                    return Err(format!(
                        "`::ignore-heading` does not accept parameter `{other}`"
                    ));
                }
            }
        }
        if body.trim().is_empty() {
            return Err("empty body: ::ignore-heading needs headings to wrap".to_string());
        }
        let mut attrs = vec![("data-orionml-no-outline".to_string(), String::new())];
        if let Some(class) = class {
            attrs.push(("class".to_string(), class));
        }
        Ok(vec![Fragment::new(
            Node::Element {
                tag: "div".to_string(),
                attrs,
                inline: false,
            },
            vec![Fragment::leaf(Node::UnsegmentedDocument {
                content: body.clone(),
            })],
        )])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
}
