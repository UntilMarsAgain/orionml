//! Expansion result shape classification and alignment.
//!
//! Expanders return fragments whose node variants make the produced shape
//! visible without rendering HTML:
//!
//! - inline nodes (including `Error { inline: true }` and
//!   `UnexpandedBlock { expected: Inline }`) are [`ActualShape::Inline`];
//! - a single `Paragraph` whose children are all inline is
//!   [`ActualShape::Paragraph`];
//! - everything else (`UnsegmentedDocument`, block-shaped `UnexpandedBlock`,
//!   `Error { inline: false }`, mixed output, or inline containers holding
//!   block descendants) is [`ActualShape::Block`].
//!
//! [`align_result`] reconciles the actual shape with the expected one:
//! block positions wrap inline output in a temporary paragraph; inline
//! positions unwrap a single paragraph or turn block output into an inline
//! error.

use crate::syntax::ast::{ExpansionShape, Fragment, Node};

/// The shape of the expansion result actually produced by an expander.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActualShape {
    /// Pure inline content.
    Inline,
    /// A single paragraph containing only inline content.
    Paragraph,
    /// Block-level content (or malformed inline containers).
    Block,
}

/// Aligns an expander's output with the shape expected at its position.
pub(super) fn align_result(
    produced: Vec<Fragment>,
    expected: ExpansionShape,
    source: &str,
) -> Vec<Fragment> {
    if produced.is_empty() {
        return Vec::new();
    }
    match expected {
        ExpansionShape::Block => match classify(&produced) {
            ActualShape::Inline => vec![Fragment::new(Node::Paragraph, produced)],
            ActualShape::Paragraph | ActualShape::Block => produced,
        },
        ExpansionShape::Inline => match classify(&produced) {
            ActualShape::Inline => produced,
            ActualShape::Paragraph => {
                let paragraph = produced.into_iter().next().expect("one paragraph");
                paragraph.children
            }
            ActualShape::Block => vec![Fragment::leaf(Node::Error {
                message: Some("inline call returned block-level output".to_string()),
                content: source.to_string(),
                inline: true,
            })],
        },
    }
}

/// Classifies the top-level fragments.
fn classify(fragments: &[Fragment]) -> ActualShape {
    if fragments.is_empty() {
        return ActualShape::Inline;
    }
    if fragments.len() == 1 && is_paragraph(&fragments[0]) {
        return ActualShape::Paragraph;
    }
    if fragments.iter().all(is_inline) {
        ActualShape::Inline
    } else {
        ActualShape::Block
    }
}

/// Whether a fragment is a paragraph whose children are all inline.
fn is_paragraph(fragment: &Fragment) -> bool {
    matches!(fragment.node, Node::Paragraph) && fragment.children.iter().all(is_inline)
}

/// Whether a fragment is an inline node with only inline descendants.
fn is_inline(fragment: &Fragment) -> bool {
    let node_is_inline = match &fragment.node {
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
        | Node::Image { .. }
        | Node::WikiLink { .. }
        | Node::Math { .. }
        | Node::HardBreak
        | Node::SoftBreak => true,
        Node::Error { inline, .. } => *inline && fragment.children.is_empty(),
        Node::UnexpandedBlock {
            expected: ExpansionShape::Inline,
            ..
        } => fragment.children.is_empty(),
        _ => false,
    };
    node_is_inline && fragment.children.iter().all(is_inline)
}
