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
//! - `Error`: a terminal node for a block that could not be expanded (or
//!   an explicit `::error` call); it carries the error message (if any),
//!   the source text of that block, and whether it is displayed inline.
//!
//! Inline nodes (produced by the natural block expander; terminal, nested
//! through `indextree` children):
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
    /// allowed; block-level output becomes an inline error.
    Inline,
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

    /// An error node: stands for a block that could not be expanded (or an
    /// explicit `::error` call). It is terminal -- never expanded or
    /// replaced again -- and carries the error message and the source text
    /// of the block.
    Error {
        /// The error message, if any: the `message` argument of `::error`,
        /// or a generated message for an unregistered template.
        message: Option<String>,
        /// The source text of the block that could not be expanded.
        content: String,
        /// Whether the error is displayed inline (inside a paragraph) rather
        /// than as a block-level diagnostic.
        inline: bool,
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
