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
//!   get `class="mdpp-external"` and wrap their children in
//!   `<span class="mdpp-external__text">…</span>`;
//! - internal wiki links (`[[…]]`) are resolved through an optional
//!   [`LinkResolver`] registered on a [`RenderContext`]; without a resolver
//!   they render in the missing/red form;
//! - math renders as a `<span>` carrying the TeX source in `data-mdpp-tex`;
//! - an `Error` node renders as an inline `<span class="mdpp-inline-error">`
//!   when it sits in inline content and as a block diagnostic box otherwise;
//! - `::css` collects page styles, `::js` and `::html js` collect scripts and
//!   assets, and `::html` sanitizes raw markup through a whitelist;
//! - block-level nodes end with a newline.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use html5ever::tendril::TendrilSink;
use html5ever::{ParseOpts, QualName, local_name, ns, parse_fragment};
use indextree::NodeId;
use markup5ever_rcdom::{Handle, NodeData, RcDom};

use crate::parser::Parser;
use crate::sanitize::{escape_script_end, sanitize, take_scripts};
use crate::syntax::ast::{DiagnosticKind, Node, TableAlignment};
use crate::syntax::tree::Tree;
use format::{
    CodeTemplateMeta, escape_attribute, escape_text, normalize_url, render_code_block,
    render_code_template, render_diagnostic, render_error, render_image, render_link, render_math,
    render_math_block, render_mermaid, render_named_problem, render_runtime, slugify, wrap,
};

mod asset;
mod elements;
mod format;
mod link;
mod variants;

pub use asset::{Asset, AssetKind, AssetMode, AssetPolicy, AssetUse, DeferredAsset};
pub use link::{LinkResolver, ResolvedLink};

use asset::{asset_link, content_hash, inline_script_tag, linked_script_tag};

const MAX_RENDER_DEPTH: usize = 16;
const MAX_MARKDOWN_NESTING: usize = 8;

/// Rendering context: host link resolver, parser configuration for nested
/// rendering, and resource emission mode.
#[derive(Default)]
pub struct RenderContext<'a> {
    links: Option<&'a dyn LinkResolver>,
    parser: Option<Parser>,
    asset_mode: AssetMode,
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
    let renderer = Renderer {
        tree,
        links: context.links,
        parser: context.parser.as_ref(),
        state: Rc::clone(&state),
    };
    let html = renderer.render_children(tree.root, false);
    let outline = outline_of(&html);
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

/// Shared per-render state. Nested renders reuse the same state so their
/// resources, features, problem counts and heading slugs merge into the
/// outer product.
struct RenderState {
    heading_slugs: HeadingSlugState,
    variant_seq: usize,
    styles: Vec<String>,
    scripts: Vec<String>,
    assets: Vec<Asset>,
    asset_hashes: HashSet<String>,
    asset_mode: AssetMode,
    features: Features,
    problems: Problems,
    variant_scope: Option<VariantScope>,
    render_depth: usize,
    markdown_depth: usize,
}

impl RenderState {
    fn new(asset_mode: AssetMode) -> Self {
        Self {
            heading_slugs: HeadingSlugState::default(),
            variant_seq: 0,
            styles: Vec::new(),
            scripts: Vec::new(),
            assets: Vec::new(),
            asset_hashes: HashSet::new(),
            asset_mode,
            features: Features::default(),
            problems: Problems::default(),
            variant_scope: None,
            render_depth: 0,
            markdown_depth: 0,
        }
    }
}

#[derive(Clone)]
struct VariantScope {
    group: String,
    value: String,
}

struct Renderer<'tree, 'links> {
    tree: &'tree Tree,
    links: Option<&'links dyn LinkResolver>,
    parser: Option<&'links Parser>,
    state: Rc<RefCell<RenderState>>,
}

#[derive(Default)]
struct HeadingSlugState {
    counts: HashMap<String, usize>,
    used: HashSet<String>,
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
            Node::Math { tex, display } => {
                self.record_feature(|features| features.math = true);
                render_math(tex, *display)
            }
            Node::Runtime { field } => render_runtime(*field),
            Node::HardBreak => "<br>\n".to_string(),
            Node::SoftBreak => "\n".to_string(),
            Node::Error { message, content } => {
                self.record_error(message.as_deref());
                render_error(message.as_deref(), content, inline)
            }
            Node::Diagnostic {
                kind,
                name,
                params,
                why,
                content,
            } => {
                self.record_diagnostic(*kind);
                render_diagnostic(
                    *kind,
                    name.as_deref(),
                    params,
                    why,
                    content.as_deref(),
                    inline,
                )
            }
            Node::Element {
                tag,
                attrs,
                inline: element_inline,
            } => {
                let rendered = elements::render_element(self, id, tag, attrs, *element_inline);
                if !inline && *element_inline && tag == "img" {
                    format!("{rendered}\n")
                } else {
                    rendered
                }
            }
            Node::InlineContent => {
                let inner = self.render_children(id, true);
                if inline || inner.is_empty() {
                    inner
                } else {
                    format!("{inner}\n")
                }
            }
            Node::Guard | Node::TemplateBoundary { .. } => self.render_children(id, inline),
            Node::Variants {
                control,
                group,
                default,
                class,
                bar_class,
                button_class,
                button_on_class,
                panel_class,
                panel_variant_class,
            } => variants::render_variants(
                self,
                id,
                *control,
                group,
                default,
                class.as_deref(),
                bar_class.as_deref(),
                button_class.as_deref(),
                button_on_class.as_deref(),
                panel_class.as_deref(),
                *panel_variant_class,
            ),
            Node::VariantPanel { .. } => self.render_children(id, false),
            Node::Heading { level } => self.render_heading(id, *level),
            Node::CodeBlock { language, content } => {
                if language.as_deref().is_some_and(|word| !word.is_empty()) {
                    self.record_feature(|features| features.highlight = true);
                }
                render_code_block(language.as_deref(), content)
            }
            Node::CodeTemplate {
                language,
                lines,
                line_start,
                highlight,
                fold,
                source,
                source_text,
                content,
            } => {
                if !language.is_empty() {
                    self.record_feature(|features| features.highlight = true);
                }
                render_code_template(&CodeTemplateMeta {
                    language,
                    lines: *lines,
                    line_start: *line_start,
                    highlight: highlight.as_deref(),
                    fold: *fold,
                    source: source.as_deref(),
                    source_text,
                    content,
                })
            }
            Node::Mermaid { source } => {
                self.record_feature(|features| features.mermaid = true);
                render_mermaid(source)
            }
            Node::MathBlock { tex } => {
                self.record_feature(|features| features.math = true);
                render_math_block(tex)
            }
            Node::Demo { content } => {
                let html = self.render_nested(content);
                let code = html.trim();
                render_code_template(&CodeTemplateMeta {
                    language: "html",
                    lines: None,
                    line_start: None,
                    highlight: None,
                    fold: None,
                    source: None,
                    source_text: "View source",
                    content: code,
                })
            }
            Node::CssResource { content } => self.render_css_resource(content),
            Node::JsResource { content, once } => self.render_js_resource(content, *once),
            Node::Svg { content } => content.clone(),
            Node::HtmlBlock { content, js, once } => {
                self.render_html_block_node(content, *js, *once)
            }
            Node::BlockQuote => {
                let inner = self.render_children(id, false);
                format!("<blockquote>\n{inner}</blockquote>\n")
            }
            Node::List {
                ordered,
                start,
                tight,
            } => self.render_list(id, *ordered, *start, *tight),
            Node::ListItem => self.render_list_item(id, false),
            Node::HorizontalRule => "<hr>\n".to_string(),
            Node::Table { .. } => {
                let inner = self.render_children(id, false);
                format!("<table>\n{inner}</table>\n")
            }
            Node::TableHead => {
                let inner = self.render_children(id, false);
                format!("<thead>\n{inner}</thead>\n")
            }
            Node::TableBody => {
                let inner = self.render_children(id, false);
                format!("<tbody>\n{inner}</tbody>\n")
            }
            Node::TableRow => {
                let inner = self.render_children(id, false);
                format!("<tr>\n{inner}</tr>\n")
            }
            Node::TableCell { header, align } => {
                let tag = if *header { "th" } else { "td" };
                let style = match align {
                    Some(TableAlignment::Left) => " style=\"text-align:left\"",
                    Some(TableAlignment::Center) => " style=\"text-align:center\"",
                    Some(TableAlignment::Right) => " style=\"text-align:right\"",
                    Some(TableAlignment::None) | None => "",
                };
                let inner = self.render_children(id, true);
                format!("<{tag}{style}>{inner}</{tag}>\n")
            }
            Node::UnsegmentedDocument { content } | Node::UnexpandedBlock { content, .. } => {
                escape_text(content)
            }
        }
    }

    fn render_heading(&self, id: NodeId, level: u8) -> String {
        let text = self.plain_text(id);
        let slug = self.unique_heading_slug(&text);
        let inner = self.render_children(id, true);
        format!(
            "<h{level} id=\"{}\">{inner}</h{level}>\n",
            escape_attribute(&slug)
        )
    }

    fn unique_heading_slug(&self, text: &str) -> String {
        let base = slugify(text);
        let mut state = self.state.borrow_mut();
        let slug_state = &mut state.heading_slugs;
        let mut count = *slug_state.counts.get(&base).unwrap_or(&0);
        let mut slug = if count == 0 {
            base.clone()
        } else {
            format!("{base}-{count}")
        };
        while slug_state.used.contains(&slug) {
            count += 1;
            slug = format!("{base}-{count}");
        }
        slug_state.used.insert(slug.clone());
        slug_state.counts.insert(base, count + 1);
        slug
    }

    fn plain_text(&self, id: NodeId) -> String {
        let Some(node) = self.tree.arena.get(id) else {
            return String::new();
        };
        match node.get() {
            Node::Text { content } | Node::Code { content } => content.clone(),
            Node::Image { alt, .. } => alt.clone(),
            Node::Svg { .. } => String::new(),
            Node::Runtime { field } => field.name().to_string(),
            Node::Math { tex, .. } => tex.clone(),
            Node::HardBreak | Node::SoftBreak => " ".to_string(),
            Node::Error { content, .. } => content.clone(),
            Node::Diagnostic { why, content, .. } => {
                if !why.is_empty() {
                    why.clone()
                } else {
                    content.clone().unwrap_or_default()
                }
            }
            _ => {
                let mut out = String::new();
                for child in id.children(&self.tree.arena) {
                    out.push_str(&self.plain_text(child));
                }
                out
            }
        }
    }

    fn render_list(&self, id: NodeId, ordered: bool, start: Option<u64>, tight: bool) -> String {
        let tag = if ordered { "ol" } else { "ul" };
        let start_attr = if ordered {
            start
                .filter(|start| *start != 1)
                .map(|start| format!(" start=\"{start}\""))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let mut inner = String::new();
        for child in id.children(&self.tree.arena) {
            if matches!(
                self.tree.arena.get(child).map(|node| node.get()),
                Some(Node::ListItem)
            ) {
                inner.push_str(&self.render_list_item(child, tight));
            } else {
                inner.push_str(&self.render_node(child, false));
            }
        }
        format!("<{tag}{start_attr}>\n{inner}</{tag}>\n")
    }

    fn render_list_item(&self, id: NodeId, tight: bool) -> String {
        let mut inner = String::new();
        for child in id.children(&self.tree.arena) {
            if tight
                && matches!(
                    self.tree.arena.get(child).map(|node| node.get()),
                    Some(Node::Paragraph)
                )
            {
                inner.push_str(&self.render_children(child, true));
            } else {
                if tight && !inner.is_empty() && !inner.ends_with('\n') {
                    inner.push('\n');
                }
                inner.push_str(&self.render_node(child, false));
            }
        }
        if !tight && inner.contains('\n') {
            format!("<li>\n{inner}</li>\n")
        } else {
            format!("<li>{inner}</li>\n")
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

    fn record_feature(&self, update: impl FnOnce(&mut Features)) {
        update(&mut self.state.borrow_mut().features);
    }

    fn record_error(&self, message: Option<&str>) {
        let unknown = message
            .is_some_and(|message| message.starts_with("no expander registered for template `"));
        let mut state = self.state.borrow_mut();
        if unknown {
            state.problems.unknown += 1;
        } else {
            state.problems.misused += 1;
        }
    }

    fn record_diagnostic(&self, kind: DiagnosticKind) {
        let mut state = self.state.borrow_mut();
        match kind {
            DiagnosticKind::Unknown => state.problems.unknown += 1,
            DiagnosticKind::Misused => state.problems.misused += 1,
        }
    }

    fn record_misused(&self) {
        self.state.borrow_mut().problems.misused += 1;
    }

    pub(super) fn next_variant_sequence(&self) -> usize {
        let mut state = self.state.borrow_mut();
        state.variant_seq += 1;
        state.variant_seq
    }

    pub(super) fn render_variant_panel(
        &self,
        group_id: &str,
        value: &str,
        panel_id: NodeId,
    ) -> String {
        let previous = self.state.borrow_mut().variant_scope.replace(VariantScope {
            group: group_id.to_string(),
            value: value.to_string(),
        });
        let out = self.render_children(panel_id, false);
        self.state.borrow_mut().variant_scope = previous;
        out
    }

    fn register_asset(&self, kind: AssetKind, content: &str) -> (String, Option<String>, bool) {
        let hash = content_hash(content);
        let mut state = self.state.borrow_mut();
        let inserted = state.asset_hashes.insert(hash.clone());
        let href = match &state.asset_mode {
            AssetMode::Inline => None,
            AssetMode::Linked { prefix } => Some(asset_link(prefix, kind, &hash)),
        };
        if inserted {
            state.assets.push(Asset {
                kind,
                hash: hash.clone(),
                content: content.to_string(),
            });
        }
        (hash, href, inserted)
    }

    fn emit_asset(&self, kind: AssetKind, content: String, policy: AssetPolicy) -> AssetUse {
        let scope = self.state.borrow().variant_scope.clone();
        if let Some(scope) = scope {
            let (hash, href, _) = self.register_asset(kind, &content);
            let key = format!(
                "{}:{}:{}:{}",
                scope.group,
                scope.value,
                kind.extension(),
                hash
            );
            return AssetUse::Deferred(DeferredAsset::new(
                scope.group,
                scope.value,
                kind,
                key,
                href,
                content,
                policy,
            ));
        }
        let (_, href, inserted) = self.register_asset(kind, &content);
        if !inserted {
            return AssetUse::Duplicate;
        }
        match href {
            Some(url) => AssetUse::Linked(url),
            None => AssetUse::Inline(content),
        }
    }

    fn register_style(&self, content: String) {
        if content.trim().is_empty() {
            return;
        }
        let mut state = self.state.borrow_mut();
        if !state.styles.contains(&content) {
            state.styles.push(content);
        }
    }

    fn register_script_tag(&self, tag: String) {
        if tag.trim().is_empty() {
            return;
        }
        let mut state = self.state.borrow_mut();
        if !state.scripts.contains(&tag) {
            state.scripts.push(tag);
        }
    }

    fn render_css_resource(&self, content: &str) -> String {
        if self.state.borrow().variant_scope.is_some() {
            match self.emit_asset(
                AssetKind::Css,
                content.to_string(),
                AssetPolicy::EveryActivation,
            ) {
                AssetUse::Deferred(asset) => format!("{}\n", asset.html()),
                _ => String::new(),
            }
        } else {
            self.register_style(content.to_string());
            String::new()
        }
    }

    fn render_js_resource(&self, content: &str, once: bool) -> String {
        let escaped = escape_script_end(content);
        let policy = if once {
            AssetPolicy::Once
        } else {
            AssetPolicy::EveryActivation
        };
        match self.emit_asset(AssetKind::Js, escaped, policy) {
            AssetUse::Inline(content) => {
                self.register_script_tag(inline_script_tag(&content));
                String::new()
            }
            AssetUse::Linked(url) => {
                self.register_script_tag(linked_script_tag(&url));
                String::new()
            }
            AssetUse::Deferred(asset) => format!("{}\n", asset.html()),
            AssetUse::Duplicate => String::new(),
        }
    }

    fn render_html_block_node(&self, content: &str, js: bool, once: bool) -> String {
        if js {
            let (remaining, scripts) = take_scripts(content);
            let mut out = String::new();
            if !scripts.is_empty() {
                out.push_str(&self.render_js_resource(&scripts, once));
            }
            if !remaining.is_empty() {
                out.push_str(&remaining);
                if !remaining.ends_with('\n') {
                    out.push('\n');
                }
            }
            return out;
        }
        let html = self.sanitize_html_block(content);
        if html.is_empty() {
            String::new()
        } else if html.ends_with('\n') {
            html
        } else {
            format!("{html}\n")
        }
    }

    fn sanitize_html_block(&self, source: &str) -> String {
        sanitize(source, &|body| self.render_markdown_slot(body))
    }

    fn render_markdown_slot(&self, body: &str) -> String {
        let exceeded = {
            let mut state = self.state.borrow_mut();
            if state.markdown_depth >= MAX_MARKDOWN_NESTING {
                true
            } else {
                state.markdown_depth += 1;
                false
            }
        };
        if exceeded {
            self.record_misused();
            return render_named_problem(
                "markdown",
                &format!(
                    "<markdown> nested more than {MAX_MARKDOWN_NESTING} levels deep; stopping here (is it including itself?)"
                ),
            );
        }
        let rendered = self.render_nested(body);
        let cleaned = self.sanitize_html_block(&rendered);
        let mut state = self.state.borrow_mut();
        state.markdown_depth = state.markdown_depth.saturating_sub(1);
        cleaned
    }

    fn render_nested(&self, source: &str) -> String {
        let exceeded = {
            let mut state = self.state.borrow_mut();
            if state.render_depth >= MAX_RENDER_DEPTH {
                true
            } else {
                state.render_depth += 1;
                false
            }
        };
        if exceeded {
            self.record_misused();
            return render_named_problem(
                "markdown",
                &format!(
                    "nested rendering exceeds {MAX_RENDER_DEPTH} levels (is something embedding itself?)"
                ),
            );
        }
        let parser = self.parser.cloned().unwrap_or_default();
        let tree = parser.parse(source);
        let html = {
            let renderer = Renderer {
                tree: &tree,
                links: self.links,
                parser: self.parser,
                state: Rc::clone(&self.state),
            };
            renderer.render_children(tree.root, false)
        };
        let mut state = self.state.borrow_mut();
        state.render_depth = state.render_depth.saturating_sub(1);
        html
    }
}

fn outline_of(html: &str) -> Vec<Heading> {
    let dom = parse_fragment(
        RcDom::default(),
        ParseOpts::default(),
        QualName::new(None, ns!(html), local_name!("body")),
        Vec::new(),
        true,
    )
    .from_utf8()
    .one(html.as_bytes());

    let mut outline = Vec::new();
    let mut stack = vec![dom.document.clone()];
    while let Some(node) = stack.pop() {
        let mut heading = 0;
        if let NodeData::Element { name, attrs, .. } = &node.data {
            if attrs
                .borrow()
                .iter()
                .any(|attr| &*attr.name.local == "data-mdpp-no-outline")
            {
                continue;
            }
            heading = match &*name.local {
                "h1" => 1,
                "h2" => 2,
                "h3" => 3,
                "h4" => 4,
                "h5" => 5,
                "h6" => 6,
                _ => 0,
            };
            if heading != 0 {
                let id = attrs
                    .borrow()
                    .iter()
                    .find(|attr| &*attr.name.local == "id")
                    .map(|attr| attr.value.to_string());
                let text = collapse_whitespace(&text_content(&node));
                outline.push(Heading {
                    level: heading,
                    text,
                    id,
                });
            }
        }
        if heading == 0 {
            for child in node.children.borrow().iter().rev() {
                stack.push(child.clone());
            }
        }
    }
    outline
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn text_content(root: &Handle) -> String {
    let mut out = String::new();
    let mut stack = vec![root.clone()];
    while let Some(node) = stack.pop() {
        match &node.data {
            NodeData::Text { contents } => out.push_str(&contents.borrow()),
            NodeData::Element { name, .. }
                if matches!(&*name.local, "script" | "style" | "template") =>
            {
                continue;
            }
            _ => {}
        }
        for child in node.children.borrow().iter().rev() {
            stack.push(child.clone());
        }
    }
    out
}

#[cfg(test)]
mod test;
