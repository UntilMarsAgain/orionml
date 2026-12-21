//! `::element` and `::style`: validated HTML wrappers.

use std::collections::HashSet;

use crate::expand::ExpandContext;
use crate::syntax::ast::{ExpansionShape, Fragment, Node};
use crate::syntax::inline::parse_inline_with_scope;

use super::args::{self, call_parts};
use super::style::{self, StyleBuilder};

const ELEMENT_TAGS: &[&str] = &[
    "div",
    "span",
    "section",
    "aside",
    "article",
    "header",
    "footer",
    "nav",
    "main",
    "figure",
    "figcaption",
    "blockquote",
    "button",
    "details",
    "summary",
    "dl",
    "dt",
    "dd",
    "time",
    "mark",
    "small",
    "strong",
    "em",
    "cite",
    "q",
    "s",
    "del",
    "ins",
    "kbd",
    "samp",
    "var",
    "sub",
    "sup",
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "td",
    "th",
    "ul",
    "ol",
    "li",
    "p",
    "pre",
    "code",
];

const MINI_STYLE: &str = "font-size: 0.9em; padding: 0.35rem 0.7rem; margin: 0.3em 0; line-height: 1.4; border-radius: 0.2rem;";

fn valid_attribute_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(ch) if ch.is_ascii_alphabetic() || matches!(ch, '_' | ':') => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':' | '.'))
}

pub(super) fn expand_element(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_wrapper(ctx, false)
}

pub(super) fn expand_style(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_wrapper(ctx, true)
}

fn expand_wrapper(ctx: &ExpandContext, style_mode: bool) -> Vec<Fragment> {
    let Some((header, body, expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    match build_wrapper(ctx, header.args.as_slice(), &body, expected, style_mode) {
        Ok(fragments) => fragments,
        Err(message) => args::error_fragments(ctx, message),
    }
}

fn build_wrapper(
    ctx: &ExpandContext,
    args_list: &[crate::syntax::call::CallArg],
    body: &str,
    expected: ExpansionShape,
    style_mode: bool,
) -> Result<Vec<Fragment>, String> {
    let name = if style_mode { "style" } else { "element" };
    if body.trim().is_empty() {
        return Err(format!(
            "content is empty: `::{name}` needs something to wrap"
        ));
    }

    let mut tag = "div".to_string();
    let mut inline = false;
    let mut attrs: Vec<(String, String)> = Vec::new();
    let mut style_builder = StyleBuilder::new();
    let mut color: Option<String> = None;
    let mut text_color: Option<String> = None;
    let mut pending_scope: Option<String> = None;
    let mut pending_colspan: Option<String> = None;
    let mut pending_rowspan: Option<String> = None;
    let mut pending_hidden = false;
    let mut pending_type: Option<String> = None;
    let mut seen = HashSet::new();

    for arg in args_list {
        if !seen.insert(arg.key.as_str()) {
            return Err(format!(
                "`::{name}` parameter `{}` was specified more than once",
                arg.key
            ));
        }
        let key = arg.key.as_str();
        match key {
            "tag" => {
                let value = args::resolve_arg(ctx, arg)?;
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    tag = "div".to_string();
                } else {
                    if trimmed != "auto" && !ELEMENT_TAGS.contains(&trimmed) {
                        return Err(format!("`tag=` does not accept `{trimmed}`"));
                    }
                    tag = trimmed.to_string();
                }
            }
            "inline" => inline = args::parse_flag(ctx, arg, false)?,
            "class" => {
                if let Some(value) = args::optional_text(ctx, arg)? {
                    attrs.push(("class".to_string(), value));
                }
            }
            "role" => {
                if let Some(value) = args::optional_text(ctx, arg)? {
                    attrs.push(("role".to_string(), value));
                }
            }
            key if key.starts_with("aria-") || key.starts_with("data-orionml-") => {
                if !valid_attribute_name(key) {
                    return Err(format!(
                        "`::{name}` parameter `{key}` is not a valid attribute name"
                    ));
                }
                attrs.push((key.to_string(), args::resolve_arg(ctx, arg)?));
            }
            "scope" if !style_mode => {
                pending_scope = Some(args::resolve_arg(ctx, arg)?);
            }
            "colspan" if !style_mode => {
                pending_colspan = Some(args::resolve_arg(ctx, arg)?);
            }
            "rowspan" if !style_mode => {
                pending_rowspan = Some(args::resolve_arg(ctx, arg)?);
            }
            "hidden" if !style_mode => {
                pending_hidden = args::parse_flag(ctx, arg, false)?;
            }
            "type" if !style_mode => {
                pending_type = Some(args::resolve_arg(ctx, arg)?.to_lowercase());
            }
            "color" if style_mode => {
                color = args::optional_text(ctx, arg)?;
            }
            "text" if style_mode => {
                text_color = args::optional_text(ctx, arg)?;
            }
            "rounded" if style_mode => {
                if !args::parse_flag(ctx, arg, true)? {
                    style_builder.push("border-radius: 0;");
                }
            }
            "height" if style_mode => {
                if let Some(value) = args::optional_text(ctx, arg)? {
                    style_builder.push(style::height_declaration(&value)?);
                }
            }
            "indent" if style_mode => {
                if let Some(value) = args::optional_text(ctx, arg)? {
                    style_builder.push(style::indent_declaration(&value)?);
                }
            }
            "mini" if style_mode => {
                if args::parse_flag(ctx, arg, false)? {
                    style_builder.push(MINI_STYLE);
                }
            }
            "name" if style_mode => {
                let _ = args::optional_text(ctx, arg)?;
            }
            key if style_mode && key.starts_with("--") => {
                let value = match &arg.value {
                    None => "on".to_string(),
                    Some(value) => value.resolve(&ctx.env.scope)?,
                };
                style_builder.add_custom(key, &value)?;
            }
            _ => {
                return Err(format!("`::{name}` does not accept parameter `{key}`"));
            }
        }
    }

    if let Some(scope) = pending_scope {
        let scope = scope.trim();
        if tag != "th" || !matches!(scope, "row" | "col" | "rowgroup" | "colgroup") {
            return Err(
                "`scope=` only accepts row / col / rowgroup / colgroup on a th tag".to_string(),
            );
        }
        attrs.push(("scope".to_string(), scope.to_string()));
    }
    for (key, value) in [
        ("colspan", pending_colspan.as_deref()),
        ("rowspan", pending_rowspan.as_deref()),
    ] {
        let Some(value) = value else {
            continue;
        };
        if !matches!(tag.as_str(), "td" | "th") {
            return Err("`colspan=` / `rowspan=` are only allowed on td / th".to_string());
        }
        let number = value
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|number| (1..=1000).contains(number))
            .ok_or_else(|| {
                "`colspan=` / `rowspan=` only accept an integer from 1 to 1000".to_string()
            })?;
        attrs.push((key.to_string(), number.to_string()));
    }
    if pending_hidden {
        attrs.push(("hidden".to_string(), String::new()));
    }
    if let Some(button_type) = pending_type {
        if tag != "button" || !matches!(button_type.as_str(), "button" | "submit" | "reset") {
            return Err("`type=` only accepts button / submit / reset on a button tag".to_string());
        }
        attrs.push(("type".to_string(), button_type));
    }

    let requires_inline = matches!(
        tag.as_str(),
        "p" | "span"
            | "button"
            | "summary"
            | "pre"
            | "code"
            | "small"
            | "strong"
            | "em"
            | "cite"
            | "q"
            | "s"
            | "del"
            | "ins"
            | "kbd"
            | "samp"
            | "var"
            | "sub"
            | "sup"
            | "time"
            | "mark"
    );
    if requires_inline {
        inline = true;
    }
    if expected == ExpansionShape::Inline {
        inline = true;
    }
    if inline && tag == "auto" {
        tag = "span".to_string();
    }

    if style_mode {
        let declarations = style::color_declarations(color.as_deref(), text_color.as_deref())?;
        for declaration in declarations {
            style_builder.push(declaration);
        }
        if let Some(style) = style_builder.finish()? {
            attrs.push(("style".to_string(), style));
        }
    }

    let children = if expected == ExpansionShape::Inline {
        parse_inline_with_scope(body.trim(), &ctx.env.scope, ctx.env.recognize_placeholders)
    } else {
        vec![Fragment::leaf(Node::UnsegmentedDocument {
            content: body.to_string(),
        })]
    };
    Ok(vec![Fragment::new(
        Node::Element { tag, attrs, inline },
        children,
    )])
}
