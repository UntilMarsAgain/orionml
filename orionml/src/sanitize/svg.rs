//! Safe inline SVG cleanup backed by html5ever.
//!
//! The sanitizer accepts exactly one `<svg>...</svg>` root, drops unsafe
//! elements and attributes, strips scripts/styles/event handlers and external
//! references, and namespaces local IDs so multiple inline SVGs can coexist in
//! one document.

use std::collections::HashMap;

use html5ever::tendril::TendrilSink;
use html5ever::{ParseOpts, ns, parse_document};
use markup5ever_rcdom::{Handle, NodeData, RcDom};

mod attrs;
#[cfg(test)]
mod tests;

use attrs::{canonical_attr, dangerous_value, rewrite_url_refs, valid_class_token};

const ALLOWED_ELEMENTS: &[&str] = &[
    "svg",
    "g",
    "defs",
    "symbol",
    "use",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "text",
    "tspan",
    "textPath",
    "title",
    "desc",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
    "mask",
    "pattern",
    "marker",
];

/// Sanitizes a complete SVG source and returns inline SVG markup.
///
/// `id_prefix` is prepended to local `id` values and to `#id` references in
/// `href` / `url(...)` values. `extra_root_attrs` are appended to the root
/// element; `class` values are merged, while other extra keys override source
/// attributes with the same name.
pub fn sanitize_svg(
    source: &str,
    id_prefix: &str,
    extra_root_attrs: &[(&str, String)],
) -> Result<String, String> {
    let lower = source.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<!entity") {
        return Err("SVG body cannot contain DOCTYPE or entity declarations".to_string());
    }

    let dom = parse_document(RcDom::default(), ParseOpts::default())
        .from_utf8()
        .one(source.as_bytes());

    let body = body_of(&dom.document).ok_or_else(|| "SVG body could not be parsed".to_string())?;
    let mut roots = Vec::new();
    for child in body.children.borrow().iter() {
        match &child.data {
            NodeData::Element { name, .. } => {
                if name.ns == ns!(svg) && &*name.local == "svg" {
                    roots.push(child.clone());
                } else {
                    return Err("SVG body must be a single complete <svg>...</svg>".to_string());
                }
            }
            NodeData::Text { contents } => {
                if !contents.borrow().trim().is_empty() {
                    return Err("SVG body must be a single complete <svg>...</svg>".to_string());
                }
            }
            NodeData::Comment { .. } | NodeData::ProcessingInstruction { .. } => {}
            NodeData::Doctype { .. } => {
                return Err("SVG body cannot contain DOCTYPE or entity declarations".to_string());
            }
            _ => {}
        }
    }
    if roots.len() != 1 {
        return Err("SVG body must be a single complete <svg>...</svg>".to_string());
    }
    let root = &roots[0];

    let mut ids = HashMap::new();
    collect_ids(root, &mut ids, id_prefix);
    Ok(render_element(root, true, &ids, extra_root_attrs))
}

fn body_of(document: &Handle) -> Option<Handle> {
    let mut stack = vec![document.clone()];
    while let Some(node) = stack.pop() {
        if let NodeData::Element { name, .. } = &node.data
            && &*name.local == "body"
        {
            return Some(node);
        }
        for child in node.children.borrow().iter() {
            stack.push(child.clone());
        }
    }
    None
}

fn collect_ids(node: &Handle, ids: &mut HashMap<String, String>, prefix: &str) {
    let NodeData::Element { name, attrs, .. } = &node.data else {
        return;
    };
    if name.ns != ns!(svg) {
        return;
    }
    let tag = name.local.as_ref();
    if !ALLOWED_ELEMENTS.contains(&tag) {
        return;
    }
    for attr in attrs.borrow().iter() {
        if &*attr.name.local == "id" {
            let id = &*attr.value;
            if valid_id(id) && !ids.contains_key(id) {
                ids.insert(id.to_string(), format!("{prefix}{id}"));
            }
        }
    }
    for child in node.children.borrow().iter() {
        collect_ids(child, ids, prefix);
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | ':'))
}

fn render_element(
    node: &Handle,
    is_root: bool,
    ids: &HashMap<String, String>,
    extra_root_attrs: &[(&str, String)],
) -> String {
    let NodeData::Element { name, attrs, .. } = &node.data else {
        return String::new();
    };
    if name.ns != ns!(svg) {
        return String::new();
    }
    let tag = name.local.as_ref();
    if !ALLOWED_ELEMENTS.contains(&tag) {
        return String::new();
    }

    let mut rendered_attrs: Vec<(String, String)> = Vec::new();
    let mut class_tokens: Vec<String> = Vec::new();

    for attr in attrs.borrow().iter() {
        let local: &str = &attr.name.local;
        let lower = local.to_ascii_lowercase();
        if lower == "href" {
            if matches!(
                tag,
                "use" | "textPath" | "linearGradient" | "radialGradient" | "pattern"
            ) && let Some(id) = attr.value.trim().strip_prefix('#')
                && let Some(mapped) = ids.get(id)
            {
                rendered_attrs.push(("href".to_string(), format!("#{mapped}")));
            }
            continue;
        }
        let Some(canonical) = canonical_attr(&lower) else {
            continue;
        };
        if canonical == "id" {
            if let Some(mapped) = ids.get(&*attr.value) {
                rendered_attrs.push(("id".to_string(), mapped.clone()));
            }
            continue;
        }
        if canonical == "class" {
            for token in attr.value.split_whitespace() {
                if valid_class_token(token) {
                    class_tokens.push(token.to_string());
                }
            }
            continue;
        }
        if is_root && extra_override(extra_root_attrs, canonical) {
            continue;
        }
        let value = &*attr.value;
        if dangerous_value(value) {
            continue;
        }
        let Some(value) = rewrite_url_refs(value, ids) else {
            continue;
        };
        rendered_attrs.push((canonical.to_string(), value));
    }

    if is_root {
        for (key, value) in extra_root_attrs {
            if *key == "class" {
                for token in value.split_whitespace() {
                    if !token.is_empty() {
                        class_tokens.push(token.to_string());
                    }
                }
            }
        }
    }
    if !class_tokens.is_empty() {
        rendered_attrs.push(("class".to_string(), class_tokens.join(" ")));
    }
    if is_root {
        for (key, value) in extra_root_attrs {
            if *key != "class" {
                rendered_attrs.push(((*key).to_string(), value.clone()));
            }
        }
    }

    let mut out = String::new();
    out.push('<');
    out.push_str(tag);
    if is_root {
        out.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
    }
    for (key, value) in &rendered_attrs {
        out.push(' ');
        out.push_str(key);
        out.push_str("=\"");
        out.push_str(&escape_attr(value));
        out.push('"');
    }
    out.push('>');
    for child in node.children.borrow().iter() {
        match &child.data {
            NodeData::Element { .. } => {
                out.push_str(&render_element(child, false, ids, extra_root_attrs));
            }
            NodeData::Text { contents } => {
                out.push_str(&escape_text(&contents.borrow()));
            }
            _ => {}
        }
    }
    out.push_str("</");
    out.push_str(tag);
    out.push('>');
    out
}

fn extra_override(extra: &[(&str, String)], key: &str) -> bool {
    extra.iter().any(|(name, _)| *name == key)
}

fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_attr(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}
