//! Expansion of template page calls.

use std::sync::Arc;

use crate::expand::ExpandContext;
use crate::syntax::ast::{ExpansionShape, Fragment, Node};
use crate::syntax::call::CallHeader;
use crate::syntax::scope::{ExpansionEnv, Scope, Value};

use super::args::{self, call_parts};
use super::pages::{self, TemplatePage};

/// Expands an unregistered call through a template page, if one exists.
pub(crate) fn expand_unregistered(ctx: &ExpandContext) -> Option<Vec<Fragment>> {
    let node = ctx.arena.get(ctx.id)?.get();
    let Node::UnexpandedBlock {
        kind,
        content,
        expected,
    } = node
    else {
        return None;
    };
    let header = kind.call_header()?;
    let key = pages::page_key(&header.name)?;
    let page = ctx.registry.template_page_by_key(&key)?;
    let (header, body, _) = call_parts(ctx)?;
    Some(expand_page(
        ctx,
        header,
        header.name.as_str(),
        &key,
        body,
        *expected,
        content,
        page,
    ))
}

#[allow(clippy::too_many_arguments)]
fn expand_page(
    ctx: &ExpandContext,
    header: &CallHeader,
    raw_name: &str,
    key: &str,
    body: String,
    expected: ExpansionShape,
    source: &str,
    page: TemplatePage,
) -> Vec<Fragment> {
    let page_source = match page {
        TemplatePage::Ready(text) => text,
        TemplatePage::Unreadable { reason } => {
            return args::error_fragments(
                ctx,
                format!("template page `{key}` is unreadable: {reason}"),
            );
        }
    };
    let kind = match resolve_kind(ctx, header, expected) {
        Ok(kind) => kind,
        Err(message) => return args::error_fragments(ctx, message),
    };
    let params = match collect_params(header) {
        Ok(params) => params,
        Err(message) => return args::error_fragments(ctx, message),
    };
    let scope = match Scope::new(
        raw_name.to_string(),
        kind,
        params,
        Value::source(body, Arc::clone(ctx.env)),
        Some(ctx.env.scope.clone()),
    ) {
        Ok(scope) => scope,
        Err(message) => return args::error_fragments(ctx, message),
    };
    let env = ExpansionEnv::new(scope, true);
    let content = Fragment::leaf(Node::UnsegmentedDocument {
        content: page_source,
    });
    let boundary = Fragment::new(
        Node::TemplateBoundary {
            expected: kind,
            source: source.to_string(),
        },
        vec![content],
    )
    .with_env(env);
    vec![boundary]
}

fn resolve_kind(
    ctx: &ExpandContext,
    header: &CallHeader,
    expected: ExpansionShape,
) -> Result<ExpansionShape, String> {
    let mut kind = expected;
    let mut seen = false;
    for arg in &header.args {
        if arg.key != "layout" {
            continue;
        }
        if expected == ExpansionShape::Inline {
            return Err(
                "inline calls are already fixed to inline and cannot specify `layout=`".to_string(),
            );
        }
        if seen {
            return Err("template parameter `layout` was specified more than once".to_string());
        }
        seen = true;
        let value = args::resolve_arg(ctx, arg)?;
        kind = match value.trim().to_ascii_lowercase().as_str() {
            "block" => ExpansionShape::Block,
            "inline" => ExpansionShape::Inline,
            other => {
                return Err(format!(
                    "template `layout=` only accepts block / inline, got `{other}`"
                ));
            }
        };
    }
    Ok(kind)
}

fn collect_params(header: &CallHeader) -> Result<Vec<(String, Value)>, String> {
    let mut params = Vec::new();
    for arg in &header.args {
        if arg.key == "layout" {
            continue;
        }
        let value = match &arg.value {
            None => Value::text("on"),
            Some(value) => value.clone(),
        };
        params.push((arg.key.clone(), value));
    }
    Ok(params)
}
