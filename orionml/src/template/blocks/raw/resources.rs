//! Page-resource blocks: `css`, `js` and `html`.

use std::sync::Arc;

use crate::expand::ExpandContext;
use crate::sanitize::{lift_markdown, sanitize_css};
use crate::syntax::ast::{Fragment, HtmlSlot, Node};
use crate::syntax::call::CallHeader;
use crate::syntax::scope::{ExpansionEnv, Scope, Value};
use crate::template::pages::{self, TemplatePage};

use super::super::super::args::{self, call_parts};
use super::{error, is_on, raw_named};

fn source_of(ctx: &ExpandContext, header: &CallHeader, body: &str) -> Result<String, String> {
    let Some(src) = raw_named(ctx, header, "src")? else {
        return Ok(body.to_string());
    };
    let Some(key) = pages::page_key(&src) else {
        return Err("`src=` needs a template page name".to_string());
    };
    match ctx.registry.template_page_by_key(&key) {
        Some(TemplatePage::Ready(text)) => Ok(text.trim_end().to_string()),
        Some(TemplatePage::Unreadable { reason }) => Err(reason),
        None => Err(format!(
            "`{key}` does not exist (write a page name without an extension)"
        )),
    }
}

pub(crate) fn expand_css(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        args::unique_args(header)?;
        let source = source_of(ctx, header, &body)?;
        let filled = substitute_checked(ctx, header, &source, &body)?;
        let css = sanitize_css(&filled);
        Ok(vec![Fragment::leaf(Node::CssResource { content: css })])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
}

pub(crate) fn expand_js(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        args::unique_args(header)?;
        let source = source_of(ctx, header, &body)?;
        let filled = substitute_checked(ctx, header, &source, &body)?;
        let once = is_on(raw_named(ctx, header, "once")?.as_deref());
        Ok(vec![Fragment::leaf(Node::JsResource {
            content: filled,
            once,
        })])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
}

pub(crate) fn expand_html(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        args::unique_args(header)?;
        let source = source_of(ctx, header, &body)?;
        let (skeleton, slot_sources) = lift_markdown(&source);
        let filled = substitute_checked(ctx, header, &skeleton, &body)?;
        let slot_env = slot_environment(ctx, header);
        let slots = slot_sources
            .into_iter()
            .map(|source| HtmlSlot {
                source,
                env: Arc::clone(&slot_env),
            })
            .collect();
        let js = is_on(raw_named(ctx, header, "js")?.as_deref());
        let once = is_on(raw_named(ctx, header, "once")?.as_deref());
        Ok(vec![Fragment::leaf(Node::HtmlBlock {
            content: filled,
            slots,
            js,
            once,
        })])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
}


/// Builds the environment for `<markdown>` slots: the lexical expansion
/// environment, plus non-reserved call parameters so `::html title=...`
/// works inside slots just like outside them.
fn slot_environment(
    ctx: &ExpandContext,
    header: &CallHeader,
) -> Arc<ExpansionEnv> {
    let params: Vec<(String, Value)> = header
        .args
        .iter()
        .filter(|arg| !matches!(arg.key.as_str(), "body" | "template" | "type"))
        .map(|arg| {
            (
                arg.key.clone(),
                arg.value
                    .clone()
                    .unwrap_or_else(|| Value::text("on")),
            )
        })
        .collect();
    if params.is_empty() {
        return Arc::clone(ctx.env);
    }
    match Scope::child(params, ctx.env.scope.clone()) {
        Ok(scope) => ExpansionEnv::new(scope, ctx.env.recognize_placeholders),
        Err(_) => Arc::clone(ctx.env),
    }
}

/// Substitutes `{{name}}`, `{{?name}}` and `{{body}}` in raw block bodies.
fn substitute_checked(
    ctx: &ExpandContext,
    header: &CallHeader,
    text: &str,
    body: &str,
) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let at = text.len() - rest.len() + start;
        let escaped = rest[..start]
            .bytes()
            .rev()
            .take_while(|&byte| byte == b'\\')
            .count()
            % 2
            == 1;
        if escaped {
            out.push_str(&rest[..start - 1]);
            out.push_str("{{");
            rest = &rest[start + 2..];
            continue;
        }
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return Err(format!("unclosed placeholder: {}", &rest[start..]));
        };
        let raw = after[..end].trim();
        let (key, optional) = match raw.strip_prefix('?') {
            Some(key) => (key.trim(), true),
            None => (raw, false),
        };
        if key.is_empty() {
            return Err("placeholder name cannot be empty".to_string());
        }
        let value = if key == "body" {
            Some(body.to_string())
        } else if let Some(arg) = args::named_arg(header, key) {
            Some(args::resolve_arg(ctx, arg)?)
        } else if ctx.env.scope.lookup(key).is_some() {
            Some(ctx.env.scope.resolve_name(key, false)?)
        } else if optional {
            Some(String::new())
        } else {
            return Err(format!("template parameter `{key}` was not provided"));
        };
        if let Some(value) = value {
            out.push_str(&reindent(&value, line_indent(text, at)));
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

fn line_indent(text: &str, at: usize) -> &str {
    let line_start = text[..at].rfind('\n').map_or(0, |newline| newline + 1);
    let line = &text[line_start..];
    let width = line.len() - line.trim_start_matches([' ', '\t']).len();
    &line[..width]
}

fn reindent(value: &str, indent: &str) -> String {
    if indent.is_empty() || !value.contains('\n') {
        return value.to_string();
    }
    let mut out = String::with_capacity(value.len() + indent.len() * value.matches('\n').count());
    for (index, line) in value.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
            if !line.trim().is_empty() {
                out.push_str(indent);
            }
        }
        out.push_str(line);
    }
    out
}
