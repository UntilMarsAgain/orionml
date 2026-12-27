//! Expansion result shape classification and alignment.
//!
//! Expanders return fragments whose node variants make the produced shape
//! visible without rendering HTML. Classification looks at the top-level
//! node payloads only (inline nodes only ever contain inline children, so
//! no recursion is needed):
//!
//! - `Error` nodes are shape-neutral: an output consisting solely of error
//!   nodes is [`ActualShape::Error`] and is accepted in either position;
//! - inline nodes (including `UnexpandedBlock { expected: Inline }`) are
//!   [`ActualShape::Inline`];
//! - a single `Paragraph` is [`ActualShape::Paragraph`];
//! - everything else (`UnsegmentedDocument`, block-shaped `UnexpandedBlock`,
//!   mixed output) is [`ActualShape::Block`].
//!
//! [`align_result`] reconciles the actual shape with the expected one:
//! block positions wrap inline output in a temporary paragraph; inline
//! positions unwrap a single paragraph or turn block output into an error
//! node.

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
    /// One or more terminal error nodes; valid in either position.
    Error,
    /// A container that explicitly carries its own inline/block rendering
    /// mode (`InlineContent` or an inline `Element`); valid unchanged in
    /// either position.
    Flexible,
}

/// Aligns an expander's output with the shape expected at its position.
pub(crate) fn align_result(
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
            ActualShape::Paragraph
            | ActualShape::Block
            | ActualShape::Error
            | ActualShape::Flexible => produced,
        },
        ExpansionShape::Inline => match classify(&produced) {
            ActualShape::Inline | ActualShape::Error | ActualShape::Flexible => produced,
            ActualShape::Paragraph => {
                let paragraph = produced.into_iter().next().expect("one paragraph");
                let env = paragraph.env;
                paragraph
                    .children
                    .into_iter()
                    .map(|mut child| {
                        if child.env.is_none() {
                            child.env = env.clone();
                        }
                        child
                    })
                    .collect()
            }
            ActualShape::Block => vec![Fragment::leaf(Node::Error {
                message: Some("inline call returned block-level output".to_string()),
                content: source.to_string(),
            })],
        },
    }
}

/// Classifies the top-level fragments.
fn classify(fragments: &[Fragment]) -> ActualShape {
    if fragments.is_empty() {
        return ActualShape::Inline;
    }
    if fragments
        .iter()
        .all(|fragment| matches!(fragment.node, Node::Error { .. } | Node::Diagnostic { .. }))
    {
        return ActualShape::Error;
    }
    if fragments.len() == 1
        && matches!(
            fragments[0].node,
            Node::InlineContent
                | Node::Element { inline: true, .. }
                | Node::TemplateBoundary { .. }
        )
    {
        return ActualShape::Flexible;
    }
    if fragments.len() == 1 && matches!(fragments[0].node, Node::Paragraph) {
        return ActualShape::Paragraph;
    }
    if fragments.iter().all(is_inline) {
        ActualShape::Inline
    } else {
        ActualShape::Block
    }
}

/// Whether a top-level fragment's node is an inline node.
fn is_inline(fragment: &Fragment) -> bool {
    matches!(
        &fragment.node,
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
            | Node::Diagnostic { .. }
            | Node::UnexpandedBlock {
                expected: ExpansionShape::Inline,
                ..
            }
    )
}
