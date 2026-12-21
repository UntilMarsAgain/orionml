//! The native `svg` meta-template: sanitized inline SVG graphics.

use crate::expand::ExpandContext;
use crate::sanitize::sanitize_svg;
use crate::syntax::ast::{Fragment, Node};

use super::super::args::{self, call_parts};
use super::media_common::{caption_of, element, error, mode_of, raw_named, size_style};

pub(super) fn expand_svg(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    let result = (|| -> Result<Vec<Fragment>, String> {
        args::validate_args(
            header,
            "svg",
            &["src", "mode", "align", "alt", "caption", "width", "height"],
        )?;
        if args::named_arg(header, "src").is_some() {
            return Err(
                "`::svg` does not support src=: write a complete <svg>...</svg> in the block body"
                    .to_string(),
            );
        }
        let source = body.trim();
        if source.is_empty() {
            return Err("missing SVG body: write a complete <svg>...</svg>".to_string());
        }
        let mode = mode_of(ctx, header, true)?;
        let alt = raw_named(ctx, header, "alt")?
            .map(|value| value.trim().to_string())
            .unwrap_or_default();
        let caption = caption_of(ctx, header)?;
        if mode == "inline" && caption.is_some() {
            return Err("mode=inline SVG cannot have a caption".to_string());
        }

        let style = size_style(ctx, header)?;
        let root_class = if mode == "inline" {
            "orionml-svg__graphic orionml-svg--inline"
        } else {
            "orionml-svg__graphic"
        };
        let mut extra_attrs: Vec<(&str, String)> = vec![("class", root_class.to_string())];
        if alt.is_empty() {
            extra_attrs.push(("aria-hidden", "true".to_string()));
        } else {
            extra_attrs.push(("role", "img".to_string()));
            extra_attrs.push(("aria-label", alt));
        }
        if !style.is_empty() {
            extra_attrs.push(("style", style));
        }

        // Validate structure and fixable attributes during expansion so
        // malformed SVGs produce a diagnostic at the call site. The final
        // sanitized markup and ID prefix are allocated at render time so
        // nested renders share one unique ID sequence.
        sanitize_svg(source, "", &extra_attrs)?;
        let svg = Fragment::leaf(Node::Svg {
            source: source.to_string(),
            extra_attrs: extra_attrs
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        });

        if mode == "inline" {
            return Ok(vec![svg]);
        }

        let mut children = vec![
            svg,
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
            vec![("class", format!("orionml-svg orionml-svg--{mode}"))],
            false,
            children,
        )])
    })();
    result.unwrap_or_else(|message| error(ctx, header, message, &body))
}
