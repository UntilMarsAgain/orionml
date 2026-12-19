//! Expansion of template page calls.

use crate::expand::ExpandContext;
use crate::syntax::ast::{BlockKind, ExpansionShape, Fragment, Node};
use crate::syntax::call::CallHeader;
use crate::syntax::scope::{ExpansionEnv, Scope, Value};

use super::args::{self, call_parts};
use super::pages::{self, TemplatePage};

/// Expands an unregistered call through a template page, if one exists.
pub(crate) fn expand_unregistered(ctx: &ExpandContext) -> Option<Vec<Fragment>> {
    let node = ctx.arena.get(ctx.id)?.get();
    let Node::UnexpandedBlock {
        kind: BlockKind::Call(header),
        content,
        expected,
    } = node
    else {
        return None;
    };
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
            return args::error_fragments(format!("template page `{key}` is unreadable: {reason}"));
        }
    };
    let kind = match resolve_kind(ctx, header, expected) {
        Ok(kind) => kind,
        Err(message) => return args::error_fragments(message),
    };
    let params = match collect_params(header) {
        Ok(params) => params,
        Err(message) => return args::error_fragments(message),
    };
    let early = match substitute_early(&page_source, ctx, &params, kind, raw_name, &body) {
        Ok(text) => text,
        Err(message) => return args::error_fragments(message),
    };
    let transformed = match rewrite_late_refs(&early) {
        Ok(text) => text,
        Err(message) => return args::error_fragments(message),
    };
    let scope = match Scope::new(
        raw_name.to_string(),
        kind,
        params,
        Value::text(body),
        Some(ctx.env.scope.clone()),
    ) {
        Ok(scope) => scope,
        Err(message) => return args::error_fragments(message),
    };
    let env = ExpansionEnv::new(scope, true);
    let content = Fragment::leaf(Node::UnsegmentedDocument {
        content: transformed,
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
        if arg.key != "type" {
            continue;
        }
        if expected == ExpansionShape::Inline {
            return Err(
                "inline calls are already fixed to inline and cannot specify `type=`".to_string(),
            );
        }
        if seen {
            return Err("template parameter `type` was specified more than once".to_string());
        }
        seen = true;
        let value = args::resolve_arg(ctx, arg)?;
        kind = match value.trim().to_ascii_lowercase().as_str() {
            "block" => ExpansionShape::Block,
            "inline" => ExpansionShape::Inline,
            other => {
                return Err(format!(
                    "template `type=` only accepts block / inline, got `{other}`"
                ));
            }
        };
    }
    Ok(kind)
}

fn collect_params(header: &CallHeader) -> Result<Vec<(String, Value)>, String> {
    let mut params = Vec::new();
    for arg in &header.args {
        if arg.key == "type" {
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

fn substitute_early(
    source: &str,
    ctx: &ExpandContext,
    params: &[(String, Value)],
    kind: ExpansionShape,
    template_name: &str,
    body: &str,
) -> Result<String, String> {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = find_unescaped(rest) {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return Err(format!("占位符没有闭合：{}", &rest[start..]));
        };
        let raw = after[..end].trim();
        let (raw, optional) = match raw.strip_prefix('?') {
            Some(raw) => (raw.trim(), true),
            None => (raw, false),
        };
        if raw.is_empty() {
            return Err("占位符的名字不能为空".to_string());
        }
        if raw.starts_with('@') {
            out.push_str(&rest[start..start + 2 + end + 2]);
            rest = &after[end + 2..];
            continue;
        }
        let value = if raw == "body" {
            Some(body.to_string())
        } else if raw == "type" {
            Some(kind_name(kind).to_string())
        } else if raw == "template" {
            Some(template_name.to_string())
        } else if let Some((_, value)) = params.iter().find(|(key, _)| key == raw) {
            Some(value.resolve(&ctx.env.scope)?)
        } else {
            None
        };
        match value {
            Some(value) => {
                let at = source.len() - rest.len() + start;
                let value = if raw == "body" {
                    value
                } else {
                    escape_inserted(&value)
                };
                out.push_str(&reindent(&value, line_indent(source, at)));
            }
            None if optional => {}
            None => return Err(format!("模板参数 `{raw}` 没有传入")),
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

fn rewrite_late_refs(source: &str) -> Result<String, String> {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = find_unescaped(rest) {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return Err(format!("占位符没有闭合：{}", &rest[start..]));
        };
        let raw = after[..end].trim();
        let (raw, optional) = match raw.strip_prefix('?') {
            Some(raw) => (raw.trim(), true),
            None => (raw, false),
        };
        if let Some(name) = raw.strip_prefix('@') {
            let name = name.trim();
            if name.is_empty() {
                return Err("占位符的名字不能为空".to_string());
            }
            out.push_str(&rest[..start]);
            out.push_str("{{");
            if optional {
                out.push('?');
            }
            out.push_str(name);
            out.push_str("}}");
        } else {
            out.push_str(&rest[..start + 2 + end + 2]);
        }
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

fn kind_name(kind: ExpansionShape) -> &'static str {
    match kind {
        ExpansionShape::Block => "block",
        ExpansionShape::Inline => "inline",
    }
}

fn escape_inserted(value: &str) -> String {
    value.replace("{{", "\\{{")
}

fn find_unescaped(text: &str) -> Option<usize> {
    let mut search = 0usize;
    while let Some(relative) = text[search..].find("{{") {
        let at = search + relative;
        if !is_escaped(text, at) {
            return Some(at);
        }
        search = at + 2;
    }
    None
}

fn is_escaped(text: &str, at: usize) -> bool {
    let bytes = text.as_bytes();
    let mut count = 0usize;
    let mut index = at;
    while index > 0 && bytes[index - 1] == b'\\' {
        count += 1;
        index -= 1;
    }
    count % 2 == 1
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
