//! Raw-content and page-resource blocks: `code`, `mermaid`, `math`, `demo`,
//! `css`, `js` and `html`.

use crate::expand::ExpandContext;
use crate::sanitize::sanitize_css;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::call::CallHeader;
use crate::template::pages::{self, TemplatePage};

use super::super::args::{self, call_parts};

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

pub(super) fn expand_code(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        let language = raw_named(ctx, header, "lang")?
            .unwrap_or_default()
            .trim()
            .to_string();

        let fold = match raw_named(ctx, header, "fold")?.as_deref().map(str::trim) {
            None | Some("") | Some("off") | Some("false") | Some("no") => None,
            Some("on") | Some("closed") => Some(false),
            Some("open") => Some(true),
            Some(other) => {
                return Err(format!("fold= only accepts on / open / off, got `{other}`"));
            }
        };

        let source = match raw_named(ctx, header, "source")?.as_deref().map(str::trim) {
            Some("") => {
                return Err("source= needs a source URL, or remove the parameter".to_string());
            }
            Some(value) if !safe_source(value) => {
                return Err(
                    "source= uses a disallowed URL scheme (javascript / data / vbscript are rejected)"
                        .to_string(),
                );
            }
            Some(value) => Some(value.to_string()),
            None => None,
        };
        let source_text = raw_named(ctx, header, "source-text")?
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| "View source".to_string());
        if source.is_none() && args::named_arg(header, "source-text").is_some() {
            return Err("source-text= requires source=".to_string());
        }

        let lines_param = raw_named(ctx, header, "lines")?.map(|value| value.trim().to_string());
        let lines_on = match lines_param.as_deref() {
            None => false,
            Some("on" | "true" | "yes" | "1") => true,
            Some("off" | "false" | "no" | "0") => false,
            Some(other) => {
                return Err(format!("lines= only accepts on / off, got `{other}`"));
            }
        };

        let start_param = raw_named(ctx, header, "start")?.map(|value| value.trim().to_string());
        let start = match start_param.as_deref() {
            None => 1,
            Some(value) => match value.parse::<usize>() {
                Ok(number) if number > 0 => number,
                _ => return Err("start= must be a positive integer starting from 1".to_string()),
            },
        };
        if start_param.is_some() && lines_param.as_deref() == Some("off") {
            return Err(
                "start= enables line numbers and cannot be combined with lines=off".to_string(),
            );
        }
        let lines_on = lines_on || start_param.is_some();

        let line_count = body.lines().count().max(1);
        let highlight = match raw_named(ctx, header, "highlight")?
            .as_deref()
            .map(str::trim)
        {
            None => None,
            Some(value) => Some(normalize_highlight(value, start, line_count)?),
        };

        Ok(vec![Fragment::leaf(Node::CodeTemplate {
            language,
            lines: (lines_param.is_some() || start_param.is_some()).then_some(lines_on),
            line_start: start_param.map(|_| start),
            highlight,
            fold,
            source,
            source_text,
            content: body.clone(),
        })])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
}

fn safe_source(value: &str) -> bool {
    let probe: String = value
        .chars()
        .filter(|ch| !ch.is_control() && !ch.is_whitespace())
        .collect();
    let lower = probe.to_ascii_lowercase();
    !["javascript:", "data:", "vbscript:"]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

fn normalize_highlight(value: &str, start: usize, line_count: usize) -> Result<String, String> {
    if value.is_empty() {
        return Err("highlight= needs line numbers, for example `2-3,5`".to_string());
    }
    let end = start.saturating_add(line_count).saturating_sub(1);
    let mut parts = Vec::new();
    for piece in value.split(',') {
        let piece = piece.trim();
        if piece.is_empty() {
            return Err(
                "highlight= contains an empty range; write ranges like `2-3,5`".to_string(),
            );
        }
        let (from, to) = match piece.split_once('-') {
            Some((from, to)) => (from.trim(), Some(to.trim())),
            None => (piece, None),
        };
        let from = parse_line_number(from, "highlight=")?;
        let to = match to {
            Some(to) => parse_line_number(to, "highlight=")?,
            None => from,
        };
        if to < from {
            return Err(format!("highlight= range `{piece}` ends before it starts"));
        }
        if from < start || to > end {
            return Err(format!(
                "highlight= range `{piece}` is outside the code block: current lines are {start}-{end}"
            ));
        }
        parts.push(if from == to {
            from.to_string()
        } else {
            format!("{from}-{to}")
        });
    }
    Ok(parts.join(","))
}

fn parse_line_number(value: &str, what: &str) -> Result<usize, String> {
    match value.parse::<usize>() {
        Ok(number) if number > 0 => Ok(number),
        _ => Err(format!("`{value}` in {what} is not a positive integer")),
    }
}

pub(super) fn expand_mermaid(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let source = body.trim();
    if source.is_empty() {
        return error(
            ctx,
            header,
            "no diagram found: add a Mermaid definition",
            &body,
        );
    }
    vec![Fragment::leaf(Node::Mermaid {
        source: source.to_string(),
    })]
}

pub(super) fn expand_math(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let tex = body.trim();
    if tex.is_empty() {
        return error(ctx, header, "no formula found: add some TeX", &body);
    }
    vec![Fragment::leaf(Node::MathBlock {
        tex: tex.to_string(),
    })]
}

pub(super) fn expand_demo(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    if body.trim().is_empty() {
        return error(
            ctx,
            header,
            "empty body: ::demo needs something to demonstrate",
            &body,
        );
    }
    vec![Fragment::leaf(Node::Demo { content: body })]
}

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

pub(super) fn expand_css(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        let source = source_of(ctx, header, &body)?;
        let filled = substitute_checked(ctx, header, &source, &body)?;
        let css = sanitize_css(&filled);
        Ok(vec![Fragment::leaf(Node::CssResource { content: css })])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
}

pub(super) fn expand_js(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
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

pub(super) fn expand_html(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        let source = source_of(ctx, header, &body)?;
        let filled = substitute_checked(ctx, header, &source, &body)?;
        let js = is_on(raw_named(ctx, header, "js")?.as_deref());
        let once = is_on(raw_named(ctx, header, "once")?.as_deref());
        Ok(vec![Fragment::leaf(Node::HtmlBlock {
            content: filled,
            js,
            once,
        })])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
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
        let key = match key.strip_prefix('@') {
            Some(key) => key.trim(),
            None => key,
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
            let at = text.len() - rest.len() + start;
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
        let mut attrs = vec![("data-mdpp-no-outline".to_string(), String::new())];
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
