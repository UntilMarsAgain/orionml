//! Layout and typographic standard templates.

use crate::expand::ExpandContext;
use crate::syntax::ast::{ExpansionShape, Fragment};

use super::super::args::{self, call_parts};
use super::super::style;
use super::support::{self, body_doc, check_args, class_with, element, inline_children, text};

fn error_result(result: Result<Vec<Fragment>, String>) -> Vec<Fragment> {
    result.unwrap_or_else(support::error)
}

pub(super) fn expand_aside(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["align", "title", "class"])?;
        let align = args::named_text(ctx, header, "align")?.unwrap_or_else(|| "right".to_string());
        let align = align.trim();
        if !matches!(align, "right" | "center" | "left") {
            return Err(format!(
                "`::aside` `align=` only accepts right / center / left, got `{align}`"
            ));
        }
        let extra = args::named_text(ctx, header, "class")?;
        let base = if align == "right" {
            "mdpp-aside".to_string()
        } else {
            format!("mdpp-aside mdpp-aside--{align}")
        };
        let class = class_with(&base, extra.as_deref());
        let mut children = Vec::new();
        if let Some(title) = args::named_text(ctx, header, "title")? {
            if !title.is_empty() {
                children.push(element(
                    "p",
                    vec![("class", "mdpp-aside__title".to_string())],
                    true,
                    inline_children(ctx, &title),
                ));
            }
        }
        if !body.trim().is_empty() {
            children.push(body_doc(&body));
        }
        Ok(vec![element(
            "aside",
            vec![("class", class)],
            false,
            children,
        )])
    })())
}

pub(super) fn expand_banner(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(
            header,
            &["text", "color", "height", "rounded", "mini", "class"],
        )?;
        let content = match args::named_text(ctx, header, "text")? {
            Some(text) => text,
            None => body,
        };
        if content.trim().is_empty() {
            return Err("content is empty: `::banner` needs text or a body".to_string());
        }
        let extra = args::named_text(ctx, header, "class")?;
        let color = args::named_text(ctx, header, "color")?;
        let mut declarations = style::color_declarations(color.as_deref(), None)?;
        if let Some(height) = args::named_text(ctx, header, "height")? {
            declarations.push(style::height_declaration(&height)?);
        }
        if !args::named_flag(ctx, header, "rounded", true)? {
            declarations.push("border-radius: 0;".to_string());
        }
        if args::named_flag(ctx, header, "mini", false)? {
            declarations.push("font-size: 0.9em; padding: 0.35rem 0.7rem; margin: 0.3em 0; line-height: 1.4; border-radius: 0.2rem;".to_string());
        }
        let base = if color.is_some() {
            "mdpp-banner mdpp-banner--tinted"
        } else {
            "mdpp-banner"
        };
        let class = class_with(base, extra.as_deref());
        let mut attrs = vec![("class", class)];
        if let Some(style) = support::style_decl(&declarations) {
            attrs.push(("style", style));
        }
        Ok(vec![element(
            "auto",
            attrs,
            false,
            vec![body_doc(&content)],
        )])
    })())
}

pub(super) fn expand_hatnote(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["icon", "title", "color", "bg", "class"])?;
        if body.trim().is_empty() {
            return Err("content is empty: `::hatnote` needs some body content".to_string());
        }
        let extra = args::named_text(ctx, header, "class")?;
        let class = class_with("mdpp-hatnote", extra.as_deref());
        let mut declarations = Vec::new();
        if let Some(color) = args::named_text(ctx, header, "color")? {
            let Some(hex) = style::normalize_hex(&color) else {
                return Err("`color=` only accepts #rgb or #rrggbb".to_string());
            };
            declarations.push(format!("--mdpp-hatnote-accent: {hex};"));
        }
        if let Some(bg) = args::named_text(ctx, header, "bg")? {
            let Some(hex) = style::normalize_hex(&bg) else {
                return Err("`bg=` only accepts #rgb or #rrggbb".to_string());
            };
            declarations.push(format!("--mdpp-hatnote-bg: {hex};"));
        }
        let mut attrs = vec![("class", class)];
        if let Some(style) = support::style_decl(&declarations) {
            attrs.push(("style", style));
        }
        let icon = args::named_text(ctx, header, "icon")?.unwrap_or_else(|| "ℹ".to_string());
        let icon = element(
            "span",
            vec![
                ("class", "mdpp-hatnote__icon".to_string()),
                ("aria-hidden", "true".to_string()),
            ],
            true,
            vec![text(icon)],
        );
        let mut body_children = Vec::new();
        if let Some(title) = args::named_text(ctx, header, "title")? {
            if !title.is_empty() {
                body_children.push(element(
                    "p",
                    vec![("class", "mdpp-hatnote__title".to_string())],
                    true,
                    inline_children(ctx, &title),
                ));
            }
        }
        body_children.push(body_doc(&body));
        let body_wrap = element(
            "div",
            vec![("class", "mdpp-hatnote__body".to_string())],
            false,
            body_children,
        );
        Ok(vec![element("div", attrs, false, vec![icon, body_wrap])])
    })())
}

pub(super) fn expand_quote(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["origin", "class"])?;
        let extra = args::named_text(ctx, header, "class")?;
        let class = class_with("mdpp-quote", extra.as_deref());
        let mut children = vec![body_doc(&body)];
        if let Some(origin) = args::named_text(ctx, header, "origin")? {
            if !origin.is_empty() {
                let mut parts = vec![text("— ")];
                parts.extend(inline_children(ctx, &origin));
                children.push(element(
                    "p",
                    vec![("class", "mdpp-quote__origin".to_string())],
                    true,
                    parts,
                ));
            }
        }
        Ok(vec![element(
            "blockquote",
            vec![("class", class)],
            false,
            children,
        )])
    })())
}

pub(super) fn expand_title(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["text", "color", "class"])?;
        let content = match args::named_text(ctx, header, "text")? {
            Some(text) => text,
            None => body,
        };
        if content.trim().is_empty() {
            return Err("content is empty: `::title` needs text or a body".to_string());
        }
        let extra = args::named_text(ctx, header, "class")?;
        let class = class_with("mdpp-title-block", extra.as_deref());
        let mut attrs = vec![("class", class)];
        if let Some(color) = args::named_text(ctx, header, "color")? {
            let declarations = style::color_declarations(None, Some(&color))?;
            if let Some(style) = support::style_decl(&declarations) {
                attrs.push(("style", style));
            }
        }
        let children = if args::named_arg(header, "text").is_some() {
            inline_children(ctx, &content)
        } else {
            vec![body_doc(&content)]
        };
        Ok(vec![element("div", attrs, true, children)])
    })())
}

pub(super) fn expand_small(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["class", "type"])?;
        let extra = args::named_text(ctx, header, "class")?;
        let class = class_with("mdpp-small", extra.as_deref());
        let declared_type = args::named_text(ctx, header, "type")?;
        let inline = expected == ExpansionShape::Inline
            || declared_type
                .as_deref()
                .is_some_and(|value| value.eq_ignore_ascii_case("inline"));
        let tag = if inline { "span" } else { "div" };
        Ok(vec![element(
            tag,
            vec![("class", class)],
            inline,
            vec![body_doc(&body)],
        )])
    })())
}

pub(super) fn expand_signature(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["class"])?;
        let extra = args::named_text(ctx, header, "class")?;
        let class = class_with("mdpp-signature", extra.as_deref());
        Ok(vec![element(
            "div",
            vec![("class", class)],
            false,
            vec![body_doc(&body)],
        )])
    })())
}

pub(super) fn expand_indent(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["indent", "class"])?;
        let Some(indent) = args::named_text(ctx, header, "indent")? else {
            return Err("`::indent` needs `indent=2` (non-negative number)".to_string());
        };
        let declaration = style::indent_declaration(&indent)?;
        let extra = args::named_text(ctx, header, "class")?;
        let class = class_with("mdpp-indent", extra.as_deref());
        Ok(vec![element(
            "div",
            vec![("class", class), ("style", declaration)],
            false,
            vec![body_doc(&body)],
        )])
    })())
}

pub(super) fn expand_flatlist(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["class"])?;
        let extra = args::named_text(ctx, header, "class")?;
        let class = class_with("mdpp-flatlist mdpp-hlist", extra.as_deref());
        Ok(vec![element(
            "div",
            vec![("class", class)],
            false,
            vec![body_doc(&body)],
        )])
    })())
}

pub(super) fn expand_fold(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    error_result((|| {
        check_args(header, &["title", "class", "open", "color"])?;
        if body.trim().is_empty() {
            return Err("content is empty: `::fold` needs a body".to_string());
        }
        let extra = args::named_text(ctx, header, "class")?;
        let class = class_with("mdpp-fold", extra.as_deref());
        let title = args::named_text(ctx, header, "title")?
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| "更多".to_string());
        let open_value = args::named_text(ctx, header, "open")?;
        let open = match open_value.as_deref().map(str::trim) {
            None => false,
            Some(value)
                if matches!(
                    value.to_ascii_lowercase().as_str(),
                    "open" | "opened" | "true" | "yes" | "on" | "1"
                ) =>
            {
                true
            }
            Some(_) => false,
        };
        let mut summary_attrs = vec![("class", "mdpp-fold__summary".to_string())];
        if let Some(color) = args::named_text(ctx, header, "color")? {
            let Some(hex) = style::normalize_hex(&color) else {
                return Err("`color=` only accepts #rgb or #rrggbb".to_string());
            };
            summary_attrs.push((
                "style",
                format!("background: {hex}; color: {};", style::text_on(&hex)),
            ));
        }
        let summary = element("summary", summary_attrs, true, vec![text(title)]);
        let mut details_attrs = vec![("class", class)];
        if open {
            details_attrs.push(("open", String::new()));
        }
        Ok(vec![element(
            "details",
            details_attrs,
            false,
            vec![summary, body_doc(&body)],
        )])
    })())
}
