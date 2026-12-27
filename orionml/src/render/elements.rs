//! Rendering for generic controlled elements.

use indextree::NodeId;

use crate::syntax::ast::Node;

use super::Renderer;
use super::format::{escape_attribute, render_error};

pub(super) fn render_element(
    renderer: &Renderer<'_, '_>,
    id: NodeId,
    tag: &str,
    attrs: &[(String, String)],
    inline: bool,
) -> String {
    let mut attr_text = String::new();
    for (key, value) in attrs {
        if !valid_attribute_name(key) {
            continue;
        }
        attr_text.push(' ');
        attr_text.push_str(key);
        attr_text.push_str("=\"");
        attr_text.push_str(&escape_attribute(value));
        attr_text.push('"');
    }
    if is_void_tag(tag) {
        if inline {
            return format!("<{tag}{attr_text}>");
        }
        return format!("<{tag}{attr_text}>\n");
    }
    if tag == "auto" {
        if inline {
            let Some(inner) = render_inline_element_children(renderer, id) else {
                return render_error(
                    Some("inline element contains block-level content"),
                    "",
                    true,
                );
            };
            return format!("<span{attr_text}>{inner}</span>");
        }
        let children: Vec<NodeId> = id.children(&renderer.tree.arena).collect();
        if children.len() == 1
            && matches!(
                renderer.tree.arena.get(children[0]).map(|node| node.get()),
                Some(Node::Paragraph)
            )
        {
            let inner = renderer.render_children(children[0], true);
            return format!("<p{attr_text}>{inner}</p>\n");
        }
        let inner = renderer.render_children(id, false);
        return format!("<div{attr_text}>\n{inner}</div>\n");
    }
    if inline {
        let Some(inner) = render_inline_element_children(renderer, id) else {
            return render_error(
                Some("inline element contains block-level content"),
                "",
                true,
            );
        };
        let element = format!("<{tag}{attr_text}>{inner}</{tag}>");
        if is_block_tag(tag) {
            format!("{element}\n")
        } else {
            element
        }
    } else {
        let inner = renderer.render_children(id, false);
        format!("<{tag}{attr_text}>\n{inner}</{tag}>\n")
    }
}

/// Whether `name` is a structurally safe HTML attribute name.
///
/// Attribute names cannot be escaped inside the generated tag, so names from
/// user-supplied `aria-*` / `data-orionml-*` parameters must be validated.
pub(super) fn valid_attribute_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(ch) if ch.is_ascii_alphabetic() || matches!(ch, '_' | ':') => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':' | '.'))
}

/// Renders children of an inline element: a single paragraph is unwrapped
/// and inline content is emitted directly. Returns `None` when block-level
/// content cannot fit inside an inline element.
fn render_inline_element_children(renderer: &Renderer<'_, '_>, id: NodeId) -> Option<String> {
    let mut out = String::new();
    let mut paragraphs = 0usize;
    for child in id.children(&renderer.tree.arena) {
        let node = renderer.tree.arena.get(child).map(|node| node.get())?;
        match node {
            Node::Paragraph => {
                paragraphs += 1;
                if paragraphs > 1 {
                    return None;
                }
                out.push_str(&renderer.render_children(child, true));
            }
            Node::InlineContent => out.push_str(&renderer.render_children(child, true)),
            Node::Text { .. }
            | Node::Code { .. }
            | Node::Emphasis
            | Node::Strong
            | Node::Strikethrough
            | Node::Highlight
            | Node::Underline
            | Node::Subscript
            | Node::Superscript
            | Node::Link { .. }
            | Node::LinkReference { .. }
            | Node::Image { .. }
            | Node::Svg { .. }
            | Node::Runtime { .. }
            | Node::WikiLink { .. }
            | Node::Math { .. }
            | Node::FootnoteRef { .. }
            | Node::Icon { .. }
            | Node::HardBreak
            | Node::SoftBreak
            | Node::Error { .. }
            | Node::Diagnostic { .. } => out.push_str(&renderer.render_node(child, true)),
            Node::Element { inline: true, .. } => out.push_str(&renderer.render_node(child, true)),
            _ => return None,
        }
    }
    Some(out)
}

/// Tags whose output behaves as a block in HTML even when the element uses
/// inline content.
fn is_block_tag(tag: &str) -> bool {
    matches!(
        tag,
        "div"
            | "p"
            | "aside"
            | "article"
            | "section"
            | "header"
            | "footer"
            | "nav"
            | "main"
            | "figure"
            | "figcaption"
            | "blockquote"
            | "details"
            | "dl"
            | "dt"
            | "dd"
            | "table"
            | "thead"
            | "tbody"
            | "tfoot"
            | "tr"
            | "td"
            | "th"
            | "ul"
            | "ol"
            | "li"
            | "pre"
            | "video"
            | "audio"
    )
}

/// HTML void elements render without a closing tag.
fn is_void_tag(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}
