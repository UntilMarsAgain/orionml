//! Syntax tree node definitions.
//!
//! The tree structure itself (parent-child and sibling relationships) is
//! provided by `indextree`: nodes are stored in an `indextree::Arena` and
//! identified by `indextree::NodeId`. This module defines the payload stored
//! on each tree node, i.e. its semantic role.
//!
//! Four node kinds are kept, corresponding to the roles in the expansion
//! pipeline and its error reporting:
//!
//! - `Root`: the root node, the structural entry point of the tree;
//! - `UnsegmentedDocument`: a document that has not been segmented yet,
//!   waiting for the document expander to split it into blocks; the whole
//!   source starts out as one such node and is the first node in the
//!   expansion queue;
//! - `UnexpandedBlock`: a block that has not been expanded yet, waiting for
//!   the block expander to dispatch it;
//! - `Error`: a terminal node for a block that could not be expanded (or
//!   an explicit `::error` call); it carries the error message (if any) and
//!   the source text of that block.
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

use crate::syntax::call::CallHeader;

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
        /// The text this block covers.
        content: String,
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
    },
}
