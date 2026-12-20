//! Shared argument handling for media blocks.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::call::CallHeader;

use super::super::args;
use super::super::style;

pub(super) fn error(
    ctx: &ExpandContext,
    _header: &CallHeader,
    message: impl Into<String>,
    body: &str,
) -> Vec<Fragment> {
    args::error_fragments_echo(ctx, message, Some(body))
}

pub(super) fn raw_named(
    ctx: &ExpandContext,
    header: &CallHeader,
    key: &str,
) -> Result<Option<String>, String> {
    match args::named_arg(header, key) {
        Some(arg) => Ok(Some(args::resolve_arg(ctx, arg)?)),
        None => Ok(None),
    }
}

pub(super) fn element(
    tag: &str,
    attrs: Vec<(&str, String)>,
    inline: bool,
    children: Vec<Fragment>,
) -> Fragment {
    Fragment::new(
        Node::Element {
            tag: tag.to_string(),
            attrs: attrs
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
            inline,
        },
        children,
    )
}

pub(super) fn mode_of(
    ctx: &ExpandContext,
    header: &CallHeader,
    allow_inline: bool,
) -> Result<&'static str, String> {
    if args::named_arg(header, "align").is_some() {
        return Err("align= was replaced by mode=; use mode=left / center / right".to_string());
    }
    let Some(value) = raw_named(ctx, header, "mode")? else {
        return Ok("center");
    };
    match value.trim() {
        "left" => Ok("left"),
        "center" => Ok("center"),
        "right" => Ok("right"),
        "inline" if allow_inline => Ok("inline"),
        "inline" => {
            Err("video and audio do not support mode=inline; use left / center / right".to_string())
        }
        other => {
            let allowed = if allow_inline {
                "left / center / right / inline"
            } else {
                "left / center / right"
            };
            Err(format!("mode= only accepts {allowed}, got `{other}`"))
        }
    }
}

pub(super) fn size_style(ctx: &ExpandContext, header: &CallHeader) -> Result<String, String> {
    let mut style = String::new();
    for (param, rule) in [("width", "max-width"), ("height", "max-height")] {
        let Some(value) = raw_named(ctx, header, param)? else {
            continue;
        };
        if value.trim().is_empty() {
            continue;
        }
        let Some(size) = style::size_value(&value, true) else {
            return Err(format!(
                "`{param}=` only accepts a number with unit px / % / em / rem / vh / vw"
            ));
        };
        style.push_str(&format!("{rule}: {size};"));
    }
    Ok(style)
}

/// Reads a caption from the `caption=` parameter only. The body is reserved
/// for the media source.
pub(super) fn caption_of(
    ctx: &ExpandContext,
    header: &CallHeader,
) -> Result<Option<String>, String> {
    Ok(raw_named(ctx, header, "caption")?
        .map(|caption| caption.trim().to_string())
        .filter(|text| !text.is_empty()))
}
