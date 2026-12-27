//! Shared syntax-tree classification enums.

use crate::syntax::call::CallHeader;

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

/// The state of a Markdown task-list item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    /// `[ ]`
    Todo,
    /// `[x]` or `[X]`
    Done,
    /// `[~]` (GitLab inapplicable task)
    Inapplicable,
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

    /// A template invocation synthesized by a dialect syntax frontend (for
    /// example a Markdown blockquote alert). The header is already parsed and
    /// `body` is the dedented body source; the node's `content` keeps the
    /// original source for diagnostics.
    Invocation {
        /// The parsed template name and arguments.
        header: CallHeader,
        /// The body source to expand as the template body.
        body: String,
    },
}

impl BlockKind {
    /// Returns the parsed call header for source call blocks and synthesized
    /// invocations.
    pub(crate) fn call_header(&self) -> Option<&CallHeader> {
        match self {
            Self::Natural => None,
            Self::Call(header) | Self::Invocation { header, .. } => Some(header),
        }
    }

    /// Returns the mutable call header for value binding.
    pub(crate) fn call_header_mut(&mut self) -> Option<&mut CallHeader> {
        match self {
            Self::Natural => None,
            Self::Call(header) | Self::Invocation { header, .. } => Some(header),
        }
    }
}

/// Classification of a structured block diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticKind {
    /// Unknown template/block name.
    Unknown,
    /// Known template/block with invalid parameters or content.
    Misused,
}
