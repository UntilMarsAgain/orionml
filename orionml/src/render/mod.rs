//! HTML rendering: the last stage of the pipeline.
//!
//! [`render_html`] walks the expanded syntax tree from its root and emits an
//! HTML fragment. It only reads the tree; parsing and expansion happened
//! earlier.
//!
//! Rendering rules:
//!
//! - text and attribute values are escaped through `html-escape` (text:
//!   `&`, `<`, `>`, `"`; attributes additionally escape `'`); nothing is
//!   emitted as raw HTML;
//! - URLs are normalized: non-ASCII characters, spaces and control
//!   characters are percent-encoded, while existing `%XX` sequences are
//!   kept; attribute escaping happens afterwards;
//! - ordinary links whose target starts with `http://`, `https://` or `//`
//!   get `class="mdpp-external"` and wrap their children in
//!   `<span class="mdpp-external__text">…</span>` (3.17);
//! - internal wiki links (`[[…]]`) are resolved here, when the tree is
//!   consumed, through an optional [`LinkResolver`] registered on a
//!   [`RenderContext`]; without a resolver (or when the resolver returns
//!   `None`) they render in the missing/red form:
//!   `class="mdpp-wikilink mdpp-wikilink--missing"`, `data-mdpp-doc`,
//!   `data-mdpp-missing="true"`, and no `href` (5.12.3);
//! - math renders as a `<span>` carrying the TeX source in `data-mdpp-tex`
//!   and as its text; typesetting is left to the front-end math library;
//! - an `Error` node renders as an inline `<span class="mdpp-inline-error">`
//!   when it sits in inline content (for example inside a paragraph) and as
//!   a block diagnostic box otherwise;
//! - block-level nodes (paragraphs, block errors) end with a newline.

use indextree::NodeId;

use crate::syntax::ast::Node;
use crate::syntax::tree::Tree;

mod link;

pub use link::{LinkResolver, ResolvedLink};

/// Rendering context: optional host-provided resolver for internal links.
#[derive(Default)]
pub struct RenderContext<'a> {
    links: Option<&'a dyn LinkResolver>,
}

impl<'a> RenderContext<'a> {
    /// Creates a context with no link resolver (wiki links become red links).
    pub fn new() -> Self {
        Self { links: None }
    }

    /// Registers a host link resolver for internal wiki links.
    pub fn with_links(mut self, links: &'a dyn LinkResolver) -> Self {
        self.links = Some(links);
        self
    }
}

/// Renders the expanded syntax tree to an HTML fragment using the default
/// context (no link resolver).
pub fn render_html(tree: &Tree) -> String {
    render_html_with(tree, &RenderContext::new())
}

/// Renders the expanded syntax tree to an HTML fragment using `context`.
pub fn render_html_with(tree: &Tree, context: &RenderContext<'_>) -> String {
    let renderer = Renderer {
        tree,
        links: context.links,
    };
    renderer.render_children(tree.root, false)
}

struct Renderer<'tree, 'links> {
    tree: &'tree Tree,
    links: Option<&'links dyn LinkResolver>,
}

impl Renderer<'_, '_> {
    fn render_children(&self, parent: NodeId, inline: bool) -> String {
        let mut out = String::new();
        for child in parent.children(&self.tree.arena) {
            out.push_str(&self.render_node(child, inline));
        }
        out
    }

    fn render_node(&self, id: NodeId, inline: bool) -> String {
        let Some(node) = self.tree.arena.get(id) else {
            return String::new();
        };
        match node.get() {
            Node::Root => self.render_children(id, false),
            Node::Paragraph => {
                let inner = self.render_children(id, true);
                if inner.is_empty() {
                    String::new()
                } else {
                    format!("<p>{inner}</p>\n")
                }
            }
            Node::Text { content } => escape_text(content),
            Node::Code { content } => format!("<code>{}</code>", escape_text(content)),
            Node::Emphasis => wrap("em", self.render_children(id, true)),
            Node::Strong => wrap("strong", self.render_children(id, true)),
            Node::Strikethrough => wrap("s", self.render_children(id, true)),
            Node::Highlight => wrap("mark", self.render_children(id, true)),
            Node::Underline => wrap("u", self.render_children(id, true)),
            Node::Subscript => wrap("sub", self.render_children(id, true)),
            Node::Superscript => wrap("sup", self.render_children(id, true)),
            Node::Link { target, title } => {
                render_link(&self.render_children(id, true), target, title.as_deref())
            }
            Node::Image { target, title, alt } => render_image(target, title.as_deref(), alt),
            Node::WikiLink { target } => self.render_wikilink(id, target),
            Node::Math { tex, display } => render_math(tex, *display),
            Node::HardBreak => "<br>\n".to_string(),
            Node::SoftBreak => "\n".to_string(),
            Node::Error { message, content } => render_error(message.as_deref(), content, inline),
            // These nodes should normally be gone after expansion. If the
            // depth limit left one behind, render its source safely as text.
            Node::UnsegmentedDocument { content } | Node::UnexpandedBlock { content, .. } => {
                escape_text(content)
            }
        }
    }

    fn render_wikilink(&self, id: NodeId, target: &str) -> String {
        let display = self.render_children(id, true);
        let resolved = self.links.and_then(|resolver| resolver.resolve(target));

        match resolved {
            Some(ResolvedLink::Node(render)) => render(&display),
            Some(ResolvedLink::Link { url, attributes }) => {
                let mut classes: Vec<String> = vec!["mdpp-wikilink".to_string()];
                let mut extra: Vec<(String, String)> = Vec::new();
                for (key, value) in attributes {
                    if key == "class" {
                        classes.extend(value.split_whitespace().map(str::to_string));
                    } else {
                        extra.push((key, value));
                    }
                }

                let mut out = String::from("<a class=\"");
                out.push_str(&escape_attribute(&classes.join(" ")));
                out.push_str("\" data-mdpp-doc=\"");
                out.push_str(&escape_attribute(target));
                out.push_str("\" href=\"");
                out.push_str(&escape_attribute(&normalize_url(&url)));
                out.push('"');
                for (key, value) in extra {
                    out.push(' ');
                    out.push_str(&key);
                    out.push_str("=\"");
                    out.push_str(&escape_attribute(&value));
                    out.push('"');
                }
                out.push('>');
                out.push_str(&display);
                out.push_str("</a>");
                out
            }
            None => {
                let doc = escape_attribute(target);
                format!(
                    "<a class=\"mdpp-wikilink mdpp-wikilink--missing\" data-mdpp-doc=\"{doc}\" data-mdpp-missing=\"true\">{display}</a>"
                )
            }
        }
    }
}

/// Wraps rendered children in an attribute-less element.
fn wrap(tag: &str, inner: String) -> String {
    format!("<{tag}>{inner}</{tag}>")
}

/// Renders an ordinary link (including autolinks).
fn render_link(children: &str, target: &str, title: Option<&str>) -> String {
    let external = is_external(target);
    let href = escape_attribute(&normalize_url(target));
    let mut out = String::from("<a");
    if external {
        out.push_str(" class=\"mdpp-external\"");
    }
    out.push_str(" href=\"");
    out.push_str(&href);
    out.push('"');
    if let Some(title) = title {
        out.push_str(" title=\"");
        out.push_str(&escape_attribute(title));
        out.push('"');
    }
    out.push('>');
    if external && !children.is_empty() {
        out.push_str("<span class=\"mdpp-external__text\">");
        out.push_str(children);
        out.push_str("</span>");
    } else {
        out.push_str(children);
    }
    out.push_str("</a>");
    out
}

/// Renders an image.
fn render_image(target: &str, title: Option<&str>, alt: &str) -> String {
    let src = escape_attribute(&normalize_url(target));
    let mut out = format!("<img src=\"{src}\" alt=\"{}\"", escape_attribute(alt));
    if let Some(title) = title {
        out.push_str(" title=\"");
        out.push_str(&escape_attribute(title));
        out.push('"');
    }
    out.push('>');
    out
}

/// Renders a math node; the front-end math library handles typesetting.
fn render_math(tex: &str, display: bool) -> String {
    let class = if display {
        "mdpp-math mdpp-math--display"
    } else {
        "mdpp-math mdpp-math--inline"
    };
    format!(
        "<span class=\"{class}\" data-mdpp-tex=\"{}\">{}</span>",
        escape_attribute(tex),
        escape_text(tex)
    )
}

/// Renders an error node in its inline or block form according to its
/// position in the tree.
fn render_error(message: Option<&str>, content: &str, inline: bool) -> String {
    if inline {
        let mut text = String::from("行内内容有问题");
        let reason = message
            .filter(|message| !message.is_empty())
            .unwrap_or(content);
        if !reason.is_empty() {
            text.push('：');
            text.push_str(reason);
        }
        format!(
            "<span class=\"mdpp-inline-error\">{}</span>",
            escape_text(&text)
        )
    } else {
        let why = message.unwrap_or("");
        let mut out = String::new();
        out.push_str("<div class=\"mdpp-template mdpp-template--problem\">\n");
        out.push_str("<p class=\"mdpp-template__head\"><span class=\"mdpp-template__badge\">块的用法有问题</span></p>\n");
        out.push_str(&format!(
            "<p class=\"mdpp-template__why\">{}</p>\n",
            escape_text(why)
        ));
        if !content.is_empty() {
            out.push_str(&format!(
                "<pre><code>{}</code></pre>\n",
                escape_text(content)
            ));
        }
        out.push_str("</div>\n");
        out
    }
}

/// Whether a link target is an external link (`http://`, `https://`, `//`).
fn is_external(target: &str) -> bool {
    target.starts_with("http://") || target.starts_with("https://") || target.starts_with("//")
}

/// Escapes text for HTML text content (`&`, `<`, `>`, `"`).
fn escape_text(text: &str) -> String {
    html_escape::encode_double_quoted_attribute(text).into_owned()
}

/// Escapes an attribute value (`&`, `<`, `>`, `"`, `'`).
fn escape_attribute(text: &str) -> String {
    html_escape::encode_quoted_attribute(text).into_owned()
}

/// Percent-encodes non-ASCII characters, spaces and control characters in a
/// URL, keeping existing `%XX` sequences untouched.
fn normalize_url(url: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";

    fn push_percent(out: &mut String, byte: u8) {
        out.push('%');
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }

    let bytes = url.as_bytes();
    let mut out = String::with_capacity(url.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            out.push_str(&url[i..i + 3]);
            i += 3;
            continue;
        }
        if byte.is_ascii_control() || byte == b' ' {
            push_percent(&mut out, byte);
            i += 1;
            continue;
        }
        if byte.is_ascii() {
            out.push(byte as char);
            i += 1;
            continue;
        }
        let ch = url[i..].chars().next().expect("valid UTF-8");
        let mut buffer = [0u8; 4];
        for encoded in ch.encode_utf8(&mut buffer).as_bytes() {
            push_percent(&mut out, *encoded);
        }
        i += ch.len_utf8();
    }
    out
}

#[cfg(test)]
mod test;
