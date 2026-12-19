//! Media blocks: `image`, `video` and `audio`.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::call::CallHeader;

use super::super::args::{self, call_parts};
use super::super::style;

fn error(
    ctx: &ExpandContext,
    _header: &CallHeader,
    message: impl Into<String>,
    body: &str,
) -> Vec<Fragment> {
    args::error_fragments_echo(ctx, message, Some(body))
}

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

fn element(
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

fn checked_source(
    ctx: &ExpandContext,
    header: &CallHeader,
    missing: &str,
) -> Result<String, String> {
    let Some(source) = raw_named(ctx, header, "src")?
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return Err(format!("缺少 src=…：{missing}"));
    };
    let probe: String = source
        .to_lowercase()
        .chars()
        .filter(|ch| !ch.is_whitespace() && !ch.is_control())
        .collect();
    if ["javascript:", "data:", "vbscript:"]
        .iter()
        .any(|bad| probe.starts_with(bad))
    {
        return Err("src 用的是不允许的协议（javascript / data / vbscript 会被拒绝）".to_string());
    }
    Ok(source)
}

fn mode_of(
    ctx: &ExpandContext,
    header: &CallHeader,
    allow_inline: bool,
) -> Result<&'static str, String> {
    let Some(value) = raw_named(ctx, header, "mode")? else {
        if args::named_arg(header, "align").is_some() {
            return Err("align= 已改为 mode=，请写 mode=left / center / right".to_string());
        }
        return Ok("center");
    };
    match value.trim() {
        "left" => Ok("left"),
        "center" => Ok("center"),
        "right" => Ok("right"),
        "inline" if allow_inline => Ok("inline"),
        "inline" => Err("视频和音频没有 mode=inline，只能 left / center / right".to_string()),
        other => {
            let allowed = if allow_inline {
                "left / center / right / inline"
            } else {
                "left / center / right"
            };
            Err(format!("mode= 只认 {allowed}，写成了 `{other}`"))
        }
    }
}

fn size_style(ctx: &ExpandContext, header: &CallHeader) -> Result<String, String> {
    let mut style = String::new();
    for (param, rule) in [("width", "max-width"), ("height", "max-height")] {
        if let Some(value) = raw_named(ctx, header, param)? {
            if let Some(size) = style::size_value(&value, true) {
                style.push_str(&format!("{rule}: {size};"));
            }
        }
    }
    Ok(style)
}

fn caption_of(
    ctx: &ExpandContext,
    header: &CallHeader,
    body: &str,
) -> Result<Option<String>, String> {
    match raw_named(ctx, header, "caption")? {
        Some(caption) => Ok(Some(caption.trim().to_string()).filter(|text| !text.is_empty())),
        None => {
            let text = body
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            Ok(Some(text).filter(|text| !text.is_empty()))
        }
    }
}

pub(super) fn expand_image(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        let source = checked_source(ctx, header, "图片模板至少要给出图片地址")?;
        let mode = mode_of(ctx, header, true)?;
        let alt = raw_named(ctx, header, "alt")?
            .map(|value| value.trim().to_string())
            .unwrap_or_default();

        if mode == "inline" {
            let has_caption = raw_named(ctx, header, "caption")?
                .is_some_and(|caption| !caption.trim().is_empty())
                || !body.trim().is_empty();
            if has_caption {
                return Err("mode=inline 的图片不能写图注".to_string());
            }
            return Ok(vec![element(
                "img",
                vec![
                    ("class", "mdpp-image mdpp-image--inline".to_string()),
                    ("src", source),
                    ("alt", alt),
                    ("loading", "lazy".to_string()),
                ],
                true,
                Vec::new(),
            )]);
        }

        let style = size_style(ctx, header)?;
        let caption = caption_of(ctx, header, &body)?;
        let mut img_attrs = vec![
            ("src", source),
            ("alt", alt),
            ("loading", "lazy".to_string()),
        ];
        if !style.is_empty() {
            img_attrs.push(("style", style));
        }
        let mut children = vec![
            element("img", img_attrs, true, Vec::new()),
            Fragment::leaf(Node::Text {
                content: "\n".to_string(),
            }),
        ];
        if let Some(caption) = caption {
            children.push(element(
                "figcaption",
                Vec::new(),
                true,
                vec![Fragment::leaf(Node::Text { content: caption })],
            ));
        }
        Ok(vec![element(
            "figure",
            vec![("class", format!("mdpp-image mdpp-image--{mode}"))],
            false,
            children,
        )])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
}

pub(super) fn expand_video(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_media(ctx, "video")
}

pub(super) fn expand_audio(ctx: &ExpandContext) -> Vec<Fragment> {
    expand_media(ctx, "audio")
}

fn expand_media(ctx: &ExpandContext, kind: &str) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        let source = checked_source(ctx, header, "至少要给出文件名字")?;
        let mode = mode_of(ctx, header, false)?;
        let style = size_style(ctx, header)?;
        let caption = caption_of(ctx, header, &body)?;
        let mut media_attrs = vec![
            ("src", source),
            ("controls", "controls".to_string()),
            ("preload", "metadata".to_string()),
        ];
        if !style.is_empty() {
            media_attrs.push(("style", style));
        }
        let mut children = vec![
            element(kind, media_attrs, true, Vec::new()),
            Fragment::leaf(Node::Text {
                content: "\n".to_string(),
            }),
        ];
        if let Some(caption) = caption {
            children.push(element(
                "figcaption",
                Vec::new(),
                true,
                vec![Fragment::leaf(Node::Text { content: caption })],
            ));
        }
        Ok(vec![element(
            "figure",
            vec![(
                "class",
                format!("mdpp-media mdpp-media--{kind} mdpp-media--{mode}"),
            )],
            false,
            children,
        )])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
}
