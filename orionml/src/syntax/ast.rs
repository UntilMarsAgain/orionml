//! Syntax tree node definitions.
//!
//! The tree structure itself (parent-child and sibling relationships) is
//! provided by `indextree`: nodes are stored in an `indextree::Arena` and
//! identified by `indextree::NodeId`. This module defines the payload stored
//! on each tree node, i.e. its semantic role.
//!
//! # Node kinds
//!
//! Block-level nodes (driven by the expansion engine):
//!
//! - `Root`: the root node, the structural entry point of the tree;
//! - `UnsegmentedDocument`: a document that has not been segmented yet,
//!   waiting for the document expander to split it into blocks; the whole
//!   source starts out as one such node and is the first node in the
//!   expansion queue;
//! - `UnexpandedBlock`: a block that has not been expanded yet, waiting for
//!   the block expander to dispatch it; `expected` records whether the
//!   expansion result must be block-shaped or inline-shaped;
//! - `Error`: a terminal node for a block or inline fragment that could not
//!   be expanded (or an explicit `::problem` call); it carries the error
//!   message (if any) and the source text.
//! - Markdown block nodes produced by the document/block parser: `Heading`,
//!   `CodeBlock`, `BlockQuote`, `List`, `ListItem`, `HorizontalRule`, and
//!   the table family (`Table`, `TableHead`, `TableBody`, `TableRow`,
//!   `TableCell`). Containers carry their block children as tree children.
//! - Built-in content and resource nodes produced by `::code`, `::mermaid`,
//!   `::math`, `::demo`, `::css`, `::js` and `::html`.
//!
//! Inline nodes (produced by the natural block expander or inline block
//! parsers; terminal, nested through `indextree` children):
//!
//! - `Paragraph`: a natural block expanded into a paragraph; its children
//!   are the inline nodes below;
//! - leaves: `Text`, `Code`, `Image`, `Math`, `HardBreak`, `SoftBreak`;
//! - containers whose children carry their content: `Emphasis`, `Strong`,
//!   `Strikethrough`, `Highlight`, `Underline`, `Subscript`, `Superscript`,
//!   `Link`, `WikiLink`.
//!
//! `Fragment` is a detached subtree (a payload plus child fragments) used by
//! the inline parser and expanders before the expansion engine materializes
//! it into the arena.
//!
//! Blocks come in two kinds ([`BlockKind`]), determined when the document
//! expander segments the document: natural blocks (ordinary text) and call
//! blocks (template invocations headed by a `::`-line ending with `:` and
//! possibly carrying an indented body). A call block's parsed header is
//! stored in its block kind, so the block expander does not parse it again.
//!
//! # Content ownership
//!
//! Nodes carry their own content (`String`), not line indices or offsets
//! into some external buffer. Rationale:
//!
//! - The grammar allows blocks within blocks (and potentially blocks that
//!   start or end mid-line), so lines are not a safe minimum unit;
//! - Expansion produces synthesized content (e.g. re-parsed template
//!   output) that exists in no source line at all -- a node referencing
//!   external text could not represent it;
//! - With owned content, a node is self-contained: nested blocks are just
//!   substrings of their parent's content, and expansion output becomes
//!   ordinary nodes indistinguishable from source-derived ones.
//!
//! Source-derived nodes hold a copy of the (preprocessed) source text they
//! cover; synthesized nodes will hold the text produced by expansion.
//! Line-based tools (the [`crate::source::lines`] module) remain available
//! for line-oriented recognition and diagnostics, but are not the unit of
//! storage.

use std::sync::Arc;

use crate::syntax::call::CallHeader;
use crate::syntax::scope::ExpansionEnv;

/// The shape of expansion result expected at a block's position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpansionShape {
    /// A block-level position: paragraphs, blocks, or inline content that
    /// gets wrapped in a temporary paragraph.
    Block,
    /// An inline position (inside a paragraph): only inline content is
    /// allowed; block-level output becomes an error node.
    Inline,
}

/// The interaction mode of a `::variants` group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariantControl {
    /// In-page choices rendered as a tab bar and panels.
    Choice,
    /// Theme-controlled panels driven externally by page CSS/JS.
    Theme,
}

/// Column alignment of a Markdown pipe-table cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableAlignment {
    /// No explicit alignment.
    None,
    /// Left-aligned (`:---`).
    Left,
    /// Center-aligned (`:---:`).
    Center,
    /// Right-aligned (`---:`).
    Right,
}

/// The kind of an unexpanded block, determined at segmentation time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockKind {
    /// A natural block: ordinary prose/text; a maximal run of non-blank
    /// lines (a blank line being a line without any visible character).
    Natural,

    /// A call block: invokes templates etc. Starts at a call header line
    /// (first non-whitespace characters `::`, ending with `:`); every
    /// following line indented strictly deeper than that line's leading
    /// whitespace belongs to it. The parsed header is carried along, so it
    /// does not have to be parsed again during expansion.
    Call(CallHeader),
}

/// Classification of a structured block diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticKind {
    /// Unknown template/block name.
    Unknown,
    /// Known template/block with invalid parameters or content.
    Misused,
}

/// A syntax tree node (the payload stored on an `indextree` tree node).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// The root node: the structural entry point of the whole syntax tree.
    /// The whole source document is carried by an `UnsegmentedDocument`
    /// node underneath it, which is what the expansion queue starts from.
    Root,

    /// An unsegmented document: not yet split into blocks; the document
    /// expander splits it into unexpanded blocks.
    UnsegmentedDocument {
        /// The text this document covers.
        content: String,
    },

    /// An unexpanded block: waiting for the block expander to dispatch it;
    /// expanding it one level may produce new unexpanded blocks or
    /// unsegmented documents.
    UnexpandedBlock {
        /// What kind of block this is (natural vs. call), as determined at
        /// segmentation time; call blocks carry their parsed header.
        kind: BlockKind,
        /// The text this block covers. For block-level natural and call
        /// blocks this is the raw source; for inline calls it is the brace
        /// body source.
        content: String,
        /// Whether the expansion result is expected to be block-shaped or
        /// inline-shaped.
        expected: ExpansionShape,
    },

    /// An error node: stands for a block or inline fragment that could not
    /// be expanded (or an explicit `::problem` call). It is terminal -- never
    /// expanded or replaced again -- and carries the error message and the
    /// source text.
    Error {
        /// The error message, if any: the `why` argument of `::problem`,
        /// or a generated message for an unregistered template.
        message: Option<String>,
        /// The source text that could not be expanded.
        content: String,
    },

    /// A structured block diagnostic with optional template name, echoed
    /// parameters, reason text and echoed source body.
    Diagnostic {
        /// Unknown block or usage problem.
        kind: DiagnosticKind,
        /// Template/block name shown in the diagnostic head.
        name: Option<String>,
        /// Resolved call parameters echoed in source order.
        params: Vec<(String, String)>,
        /// Human-readable reason (empty for unknown blocks).
        why: String,
        /// Optional echoed source content.
        content: Option<String>,
    },

    /// A wrapper around a template page expansion whose output shape is
    /// aligned after the entire template subtree has expanded.
    TemplateBoundary {
        /// Expected shape at the call site.
        expected: ExpansionShape,
        /// Original call source, used if inline alignment fails.
        source: String,
    },

    /// An ATX heading (`#` .. `######`); its children are inline nodes.
    Heading {
        /// Heading level, from 1 through 6.
        level: u8,
    },

    /// A fenced code block (raw content, never parsed).
    CodeBlock {
        /// Language word from the info string, if any.
        language: Option<String>,
        /// Raw code content, including trailing newlines from the source.
        content: String,
    },

    /// A `::code` template block with optional line numbers, highlights,
    /// folding and a source link.
    CodeTemplate {
        /// Language word for the `language-*` class (empty for none).
        language: String,
        /// Explicit `lines=` state, if the parameter was given.
        lines: Option<bool>,
        /// Starting display line number from `start=`, if given.
        line_start: Option<usize>,
        /// Normalized highlight ranges from `highlight=`, if given.
        highlight: Option<String>,
        /// Fold state: `Some(false)` closed, `Some(true)` open.
        fold: Option<bool>,
        /// Optional source URL.
        source: Option<String>,
        /// Link text for the source URL.
        source_text: String,
        /// Raw code content.
        content: String,
    },

    /// A `::mermaid` diagram source block.
    Mermaid {
        /// Trimmed mermaid source.
        source: String,
    },

    /// A `::math` display formula block.
    MathBlock {
        /// Trimmed TeX source.
        tex: String,
    },

    /// A `::demo` block: its body is rendered and shown as HTML source.
    Demo {
        /// Source body to render at render time.
        content: String,
    },

    /// A `::css` block collecting a page-level style.
    CssResource {
        /// Sanitized CSS text.
        content: String,
    },

    /// A `::js` block collecting a page-level script.
    JsResource {
        /// Raw JavaScript content (escaped when registered).
        content: String,
        /// Whether the script uses the `once` activation policy.
        once: bool,
    },

    /// A `::svg` block containing sanitized inline SVG markup.
    Svg {
        /// Sanitized inline `<svg>...</svg>` markup.
        content: String,
    },

    /// A `::html` block with controlled raw HTML output.
    HtmlBlock {
        /// Raw HTML source to sanitize or emit.
        content: String,
        /// Whether trusted raw HTML/script mode was requested.
        js: bool,
        /// Whether extracted scripts use the `once` policy.
        once: bool,
    },

    /// A blockquote containing block-level children.
    BlockQuote,

    /// A Markdown list. Its children are [`Node::ListItem`] nodes.
    List {
        /// Whether this is an ordered list.
        ordered: bool,
        /// The starting number of an ordered list (if ordered).
        start: Option<u64>,
        /// Whether the list is tight (paragraph wrappers are omitted).
        tight: bool,
    },

    /// One item of a Markdown list; its children are block-level nodes.
    ListItem,

    /// A thematic break / horizontal rule.
    HorizontalRule,

    /// A GFM pipe table. Its children are [`Node::TableHead`] and an
    /// optional [`Node::TableBody`].
    Table {
        /// Alignment of each column.
        alignments: Vec<TableAlignment>,
    },

    /// The header row group of a table; children are `TableRow` nodes.
    TableHead,

    /// The body row group of a table; children are `TableRow` nodes.
    TableBody,

    /// One table row; children are `TableCell` nodes.
    TableRow,

    /// One table cell; children are inline nodes.
    TableCell {
        /// Whether this is a header cell (`th` rather than `td`).
        header: bool,
        /// Column alignment, if explicitly specified.
        align: Option<TableAlignment>,
    },

    /// A generic safe HTML element created by the `::element` and `::style`
    /// meta-templates. Children are block-level fragments (or inline fragments
    /// when created from an inline call).
    Element {
        /// Whitelisted tag name, or `auto` for p/div selection by children.
        tag: String,
        /// Whitelisted attributes, in source order.
        attrs: Vec<(String, String)>,
        /// Whether children should be rendered as inline content.
        inline: bool,
    },

    /// Inline content produced by `::text` or `::inline`. It renders its
    /// children without adding a paragraph wrapper and is accepted in both
    /// block and inline positions.
    InlineContent,

    /// A transactional container expanded by `::guard`; a post-expansion pass
    /// removes the node or collapses its subtree to one error.
    Guard,

    /// A `::variants` container. Its children are [`Node::VariantPanel`] nodes.
    Variants {
        /// Choice tabs or externally controlled theme panels.
        control: VariantControl,
        /// Group ID prefix.
        group: String,
        /// Normalized default option value.
        default: String,
        /// Container class.
        class: Option<String>,
        /// Tab bar class (choice mode).
        bar_class: Option<String>,
        /// Tab button class (choice mode).
        button_class: Option<String>,
        /// Extra class for the selected tab button (choice mode).
        button_on_class: Option<String>,
        /// Panel class.
        panel_class: Option<String>,
        /// Append a `--value` variant class to panels.
        panel_variant_class: bool,
    },

    /// One panel of a `::variants` container; its children are block nodes.
    VariantPanel {
        /// Normalized option value.
        value: String,
        /// Display label used by tab buttons / print styles.
        label: String,
    },

    /// A paragraph: the expansion of a natural block. Its children are the
    /// inline syntax tree parsed from the block's text.
    Paragraph,

    /// Plain text, with escapes and entities already decoded.
    Text {
        /// The decoded text content.
        content: String,
    },

    /// An inline code span.
    Code {
        /// The literal code content (newlines folded to spaces).
        content: String,
    },

    /// Emphasis (`*内容*`).
    Emphasis,

    /// Strong emphasis (`**内容**`).
    Strong,

    /// Strikethrough (`~~内容~~`).
    Strikethrough,

    /// Highlight (`==内容==`).
    Highlight,

    /// Underline (`__内容__`).
    Underline,

    /// Subscript (`_内容_`).
    Subscript,

    /// Superscript (`^内容^`).
    Superscript,

    /// A link (`[文字](目标 "标题")` or an autolink); its children are the
    /// link text / display nodes.
    Link {
        /// The link destination, as written (with target spaces already
        /// encoded as `%20`); URL normalization happens when rendering.
        target: String,
        /// The optional title.
        title: Option<String>,
    },

    /// An image (`![替代文字](目标 "标题")`).
    Image {
        /// The image source, as written (with target spaces already encoded
        /// as `%20`).
        target: String,
        /// The optional title.
        title: Option<String>,
        /// The plain-text alternative text (inline markup stripped).
        alt: String,
    },

    /// An internal wiki link (`[[目标|显示文字]]`); its child is a `Text`
    /// node holding the display text. The target is kept verbatim; link
    /// resolution and colour are decided when the tree is consumed.
    WikiLink {
        /// The raw target (before `|`).
        target: String,
    },

    /// A math formula (`$…$` or `$$…$$`); the front-end math library is
    /// responsible for typesetting it.
    Math {
        /// The TeX source.
        tex: String,
        /// Whether this is a display (`$$…$$`) formula.
        display: bool,
    },

    /// A browser runtime placeholder such as `{{runtime.datetime.utc}}`.
    /// The renderer emits a marker that the default JavaScript fills in.
    Runtime {
        /// The runtime field to bind in the browser.
        field: crate::env::RuntimeField,
    },

    /// A hard line break (two or more trailing spaces, or a backslash,
    /// before a newline).
    HardBreak,

    /// A soft line break (an ordinary newline inside the paragraph).
    SoftBreak,
}

/// A detached syntax tree fragment: a node payload plus its child fragments.
///
/// Expanders that build subtrees (notably the natural block expander, which
/// runs the inline parser) return fragments; the expansion engine materializes
/// them into the arena, attaching children in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    /// The payload of this fragment's root node.
    pub node: Node,
    /// Child fragments, attached as children of this fragment's node.
    pub children: Vec<Fragment>,
    /// An explicit expansion environment for this fragment and its
    /// descendants; `None` inherits the current task's environment.
    pub env: Option<Arc<ExpansionEnv>>,
}

impl Fragment {
    /// Creates a fragment with no children.
    pub fn leaf(node: Node) -> Self {
        Self {
            node,
            children: Vec::new(),
            env: None,
        }
    }

    /// Creates a fragment with children.
    pub fn new(node: Node, children: Vec<Fragment>) -> Self {
        Self {
            node,
            children,
            env: None,
        }
    }

    /// Attaches an explicit expansion environment to this fragment.
    pub fn with_env(mut self, env: Arc<ExpansionEnv>) -> Self {
        self.env = Some(env);
        self
    }
}
