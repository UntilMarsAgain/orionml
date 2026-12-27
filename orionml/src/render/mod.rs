//! HTML rendering: the last stage of the pipeline.
//!
//! Rendering walks the expanded syntax tree from its root and emits an HTML
//! fragment while a per-render collector gathers page styles, scripts,
//! external assets, outline entries, feature flags and problem counts.
//!
//! Rendering rules:
//!
//! - text and attribute values are escaped through `html-escape`; nothing is
//!   emitted as raw HTML unless produced by explicit sanitized or resource
//!   paths;
//! - URLs are normalized: non-ASCII characters, spaces and control characters
//!   are percent-encoded, while existing `%XX` sequences are kept;
//! - ordinary links whose target starts with `http://`, `https://` or `//`
//!   get `class="orionml-external"` and wrap their children in
//!   `<span class="orionml-external__text">…</span>`;
//! - internal wiki links (`[[…]]`) are resolved through an optional
//!   [`LinkResolver`] registered on a [`RenderContext`]; without a resolver
//!   they render in the missing/red form;
//! - math renders as a `<span>` carrying the TeX source in `data-orionml-tex`;
//! - an `Error` node renders as an inline `<span class="orionml-inline-error">`
//!   when it sits in inline content and as a block diagnostic box otherwise;
//! - `::css` collects page styles, `::js` and `::html js` collect scripts and
//!   assets, and `::html` sanitizes raw markup through a whitelist;
//! - block-level nodes end with a newline.

use std::cell::RefCell;
use std::rc::Rc;

use crate::parser::Parser;
use crate::syntax::tree::Tree;

mod asset;
mod elements;
mod footnotes;
mod format;
mod link;
mod link_refs;
mod outline;
mod renderer;
mod renderer_nodes;
mod resources;
mod state;
mod variants;

pub use asset::{Asset, AssetKind, AssetMode, AssetPolicy, AssetUse, DeferredAsset};
pub use link::{LinkResolver, ResolvedLink};

use outline::outline_of;
use renderer::Renderer;
use state::{RenderRecursion, RenderState};

/// Default maximum recursion depth for render-time nested rendering
/// (`::demo` and `<markdown>` slots). This is independent from the parser's
/// expansion depth.
pub const DEFAULT_MAX_RENDER_DEPTH: usize = 64;

/// Rendering context: host link resolver, parser configuration for nested
/// rendering, render recursion limit, and resource emission mode.
pub struct RenderContext<'a> {
    links: Option<&'a dyn LinkResolver>,
    parser: Option<Parser>,
    asset_mode: AssetMode,
    max_render_depth: usize,
}

impl Default for RenderContext<'_> {
    fn default() -> Self {
        Self {
            links: None,
            parser: None,
            asset_mode: AssetMode::default(),
            max_render_depth: DEFAULT_MAX_RENDER_DEPTH,
        }
    }
}

impl<'a> RenderContext<'a> {
    /// Creates a context with no link resolver and inline resources.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a host link resolver for internal wiki links.
    pub fn with_links(mut self, links: &'a dyn LinkResolver) -> Self {
        self.links = Some(links);
        self
    }

    /// Supplies the parser configuration used for render-time nested
    /// rendering (`::demo`, `::html` `<markdown>` slots).
    pub fn with_parser(mut self, parser: Parser) -> Self {
        self.parser = Some(parser);
        self
    }

    /// Sets the recursion budget for render-time nested rendering (`::demo`
    /// and `<markdown>` slots). This is independent from
    /// [`Parser::max_depth`], which only limits parse/expansion depth.
    ///
    /// Defaults to [`DEFAULT_MAX_RENDER_DEPTH`] (64).
    pub fn with_max_render_depth(mut self, max_render_depth: usize) -> Self {
        self.max_render_depth = max_render_depth;
        self
    }

    /// Selects how scripts and other external assets are emitted.
    pub fn with_asset_mode(mut self, mode: AssetMode) -> Self {
        self.asset_mode = mode;
        self
    }

    /// Enables linked asset mode with a URL prefix relative to the page.
    pub fn with_asset_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.asset_mode = AssetMode::Linked {
            prefix: prefix.into(),
        };
        self
    }
}

/// Feature flags discovered while rendering.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Features {
    /// A language-tagged code fence or `::code lang=...` was rendered.
    pub highlight: bool,
    /// Inline or block math was rendered.
    pub math: bool,
    /// A non-empty `::mermaid` block was rendered.
    pub mermaid: bool,
    /// A Lucide icon placeholder was rendered.
    pub icons: bool,
}

/// One heading collected from the final rendered HTML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// Heading level, 1 through 6.
    pub level: u8,
    /// Heading plain text with whitespace collapsed and trimmed.
    pub text: String,
    /// Heading `id` attribute, if present.
    pub id: Option<String>,
}

/// Counts of diagnostics emitted during rendering.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Problems {
    /// Unregistered template/block calls.
    pub unknown: usize,
    /// Known templates or blocks used incorrectly, including `::problem`.
    pub misused: usize,
}

/// The complete product of one render pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// Body HTML without collected page styles or scripts.
    pub html: String,
    /// Registered external assets (always includes emitted scripts).
    pub assets: Vec<Asset>,
    /// Page-level CSS strings in first-use order, deduplicated by content.
    pub styles: Vec<String>,
    /// Complete page-level script tags in first-use order.
    pub scripts: Vec<String>,
    /// Document outline collected from the final HTML.
    pub outline: Vec<Heading>,
    /// Front-end feature flags discovered while rendering.
    pub features: Features,
    /// Diagnostic counts.
    pub problems: Problems,
}

impl Rendered {
    /// Returns the text of the first non-empty level-1 heading.
    pub fn title(&self) -> Option<&str> {
        self.outline
            .iter()
            .find(|heading| heading.level == 1 && !heading.text.is_empty())
            .map(|heading| heading.text.as_str())
    }

    /// Assembles a fragment with collected styles first, then body HTML,
    /// then collected page scripts.
    pub fn html_with_styles(&self) -> String {
        if self.styles.is_empty() && self.scripts.is_empty() {
            return self.html.clone();
        }
        let mut out = String::new();
        for css in &self.styles {
            out.push_str("<style>\n");
            out.push_str(css);
            out.push_str("\n</style>\n");
        }
        out.push_str(&self.html);
        for script in &self.scripts {
            out.push_str(script);
        }
        out
    }
}

/// Renders the expanded tree into a full [`Rendered`] product using the
/// default context.
pub fn render(tree: &Tree) -> Rendered {
    render_with(tree, &RenderContext::new())
}

/// Renders the expanded tree into a full [`Rendered`] product using
/// `context`.
pub fn render_with(tree: &Tree, context: &RenderContext<'_>) -> Rendered {
    let state = Rc::new(RefCell::new(RenderState::new(context.asset_mode.clone())));
    let recursion = Rc::new(RenderRecursion::default());
    let renderer = Renderer::new(
        tree,
        context.links,
        context.parser.as_ref(),
        Rc::clone(&state),
        Rc::clone(&recursion),
        context.max_render_depth,
        String::new(),
    );
    let mut html = renderer.render_children(tree.root, false);
    let outline = outline_of(&html);
    html.push_str(&renderer.render_footnotes_section());
    let stopped = recursion.exceeded();
    if stopped > 0 {
        state.borrow_mut().problems.misused += stopped;
    }
    let state = state.borrow();
    Rendered {
        html,
        assets: state.assets.clone(),
        styles: state.styles.clone(),
        scripts: state.scripts.clone(),
        outline,
        features: state.features,
        problems: state.problems,
    }
}

/// Renders the expanded tree using linked assets with `prefix` as the URL
/// prefix, returning both the HTML links and the asset contents to write.
pub fn render_with_assets(
    tree: &Tree,
    context: &RenderContext<'_>,
    prefix: impl Into<String>,
) -> Rendered {
    let linked = RenderContext {
        links: context.links,
        parser: context.parser.clone(),
        asset_mode: AssetMode::Linked {
            prefix: prefix.into(),
        },
        max_render_depth: context.max_render_depth,
    };
    render_with(tree, &linked)
}

/// Renders the expanded tree to an HTML fragment with inline resources,
/// using the default context.
pub fn render_html(tree: &Tree) -> String {
    render(tree).html_with_styles()
}

/// Renders the expanded tree to an HTML fragment with inline resources,
/// using `context`.
pub fn render_html_with(tree: &Tree, context: &RenderContext<'_>) -> String {
    render_with(tree, context).html_with_styles()
}

#[cfg(test)]
mod test;
