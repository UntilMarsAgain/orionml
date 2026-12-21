//! Media blocks: `image`, `video` and `audio`.

use crate::expand::ExpandContext;
use crate::syntax::ast::Fragment;

use super::super::args::{self, call_parts};
use super::media_common::{caption_of, element, error, mode_of, raw_named, size_style};
use super::source::{MediaKind, resolve_media_source};

pub(super) fn expand_image(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        args::validate_args(
            header,
            "image",
            &[
                "src", "encoding", "mime", "mode", "align", "alt", "caption", "width", "height",
            ],
        )?;
        let prefix = format!("orionml-image-{}-", ctx.id);
        let source = resolve_media_source(ctx, header, MediaKind::Image, &body, &prefix)?;
        let mode = mode_of(ctx, header, true)?;
        let alt = raw_named(ctx, header, "alt")?
            .map(|value| value.trim().to_string())
            .unwrap_or_default();
        let caption = caption_of(ctx, header)?;

        if mode == "inline" {
            if caption.is_some() {
                return Err("mode=inline images cannot have a caption".to_string());
            }
            return Ok(vec![element(
                "img",
                vec![
                    ("class", "orionml-image orionml-image--inline".to_string()),
                    ("src", source),
                    ("alt", alt),
                    ("loading", "lazy".to_string()),
                ],
                true,
                Vec::new(),
            )]);
        }

        let style = size_style(ctx, header)?;
        let mut img_attrs = vec![
            ("src", source),
            ("alt", alt),
            ("loading", "lazy".to_string()),
        ];
        if !style.is_empty() {
            img_attrs.push(("style", style));
        }
        let mut children = vec![element("img", img_attrs, true, Vec::new())];
        if let Some(caption) = caption {
            children.push(element(
                "figcaption",
                Vec::new(),
                true,
                vec![Fragment::leaf(crate::syntax::ast::Node::Text {
                    content: caption,
                })],
            ));
        }
        Ok(vec![element(
            "figure",
            vec![("class", format!("orionml-image orionml-image--{mode}"))],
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
        args::validate_args(
            header,
            kind,
            &[
                "src", "encoding", "mime", "mode", "align", "caption", "width", "height",
            ],
        )?;
        let media_kind = match kind {
            "video" => MediaKind::Video,
            _ => MediaKind::Audio,
        };
        let prefix = format!("orionml-{kind}-{}-", ctx.id);
        let source = resolve_media_source(ctx, header, media_kind, &body, &prefix)?;
        let mode = mode_of(ctx, header, false)?;
        let style = size_style(ctx, header)?;
        let caption = caption_of(ctx, header)?;
        let mut media_attrs = vec![
            ("src", source),
            ("controls", "controls".to_string()),
            ("preload", "metadata".to_string()),
        ];
        if !style.is_empty() {
            media_attrs.push(("style", style));
        }
        let mut children = vec![element(kind, media_attrs, true, Vec::new())];
        if let Some(caption) = caption {
            children.push(element(
                "figcaption",
                Vec::new(),
                true,
                vec![Fragment::leaf(crate::syntax::ast::Node::Text {
                    content: caption,
                })],
            ));
        }
        Ok(vec![element(
            "figure",
            vec![(
                "class",
                format!("orionml-media orionml-media--{kind} orionml-media--{mode}"),
            )],
            false,
            children,
        )])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
}
