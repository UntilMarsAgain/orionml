//! Template-boundary shape alignment after subtree expansion.

use indextree::NodeId;

use crate::syntax::ast::{ExpansionShape, Node};
use crate::syntax::tree::Tree;

/// Aligns template page boundary nodes after the whole template subtree has
/// been expanded. Boundaries are processed bottom-up so nested template calls
/// are classified after their own output has been aligned.
pub(super) fn align_template_boundaries(tree: &mut Tree) {
    let root = tree.root;
    align_boundary_children(tree, root);
}

fn align_boundary_children(tree: &mut Tree, parent: NodeId) {
    let children: Vec<NodeId> = parent.children(&tree.arena).collect();
    for child in children {
        if tree.arena.get(child).is_none() {
            continue;
        }
        align_boundary_children(tree, child);
        let boundary = match tree.arena.get(child).map(|node| node.get()) {
            Some(Node::TemplateBoundary { expected, source }) => Some((*expected, source.clone())),
            _ => None,
        };
        if let Some((expected, source)) = boundary {
            align_boundary(tree, child, expected, &source);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoundaryShape {
    Inline,
    Paragraph,
    Block,
    Error,
    Flexible,
}

fn classify_boundary(tree: &Tree, children: &[NodeId]) -> BoundaryShape {
    let nodes: Vec<&Node> = children
        .iter()
        .filter_map(|id| tree.arena.get(*id).map(|node| node.get()))
        .filter(|node| !is_shape_neutral_node(node))
        .collect();
    if nodes.is_empty() {
        return BoundaryShape::Inline;
    }
    if nodes
        .iter()
        .all(|node| matches!(node, Node::Error { .. } | Node::Diagnostic { .. }))
    {
        return BoundaryShape::Error;
    }
    if nodes.len() == 1
        && matches!(
            nodes[0],
            Node::InlineContent | Node::Element { inline: true, .. }
        )
    {
        return BoundaryShape::Flexible;
    }
    if nodes.len() == 1 && matches!(nodes[0], Node::Paragraph) {
        return BoundaryShape::Paragraph;
    }
    if nodes.iter().all(|node| node_is_inline(node)) {
        BoundaryShape::Inline
    } else {
        BoundaryShape::Block
    }
}

/// Resource nodes do not contribute visible DOM nodes at render time, so they
/// must not change the shape classification of a template expansion.
fn is_shape_neutral_node(node: &Node) -> bool {
    matches!(node, Node::CssResource { .. } | Node::JsResource { .. })
}

fn node_is_inline(node: &Node) -> bool {
    matches!(
        node,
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
            | Node::InlineContent
            | Node::Element { inline: true, .. }
            | Node::UnexpandedBlock {
                expected: ExpansionShape::Inline,
                ..
            }
    )
}

fn align_boundary(tree: &mut Tree, id: NodeId, expected: ExpansionShape, source: &str) {
    let children: Vec<NodeId> = id.children(&tree.arena).collect();
    let shape = classify_boundary(tree, &children);
    match expected {
        ExpansionShape::Block => match shape {
            BoundaryShape::Inline => {
                let paragraph = tree.arena.new_node(Node::Paragraph);
                id.insert_before(paragraph, &mut tree.arena);
                let mut seen_content = false;
                for child in children {
                    let neutral = tree
                        .arena
                        .get(child)
                        .is_some_and(|node| is_shape_neutral_node(node.get()));
                    if neutral {
                        if seen_content {
                            id.insert_before(child, &mut tree.arena);
                        } else {
                            paragraph.insert_before(child, &mut tree.arena);
                        }
                    } else {
                        seen_content = true;
                        paragraph.append(child, &mut tree.arena);
                    }
                }
                id.detach(&mut tree.arena);
            }
            BoundaryShape::Paragraph
            | BoundaryShape::Block
            | BoundaryShape::Error
            | BoundaryShape::Flexible => unwrap_boundary(tree, id, &children),
        },
        ExpansionShape::Inline => match shape {
            BoundaryShape::Inline | BoundaryShape::Error | BoundaryShape::Flexible => {
                unwrap_boundary(tree, id, &children);
            }
            BoundaryShape::Paragraph => {
                let paragraph = children
                    .iter()
                    .copied()
                    .find(|child| {
                        matches!(
                            tree.arena.get(*child).map(|node| node.get()),
                            Some(Node::Paragraph)
                        )
                    })
                    .expect("paragraph shape has a paragraph child");
                let inner: Vec<NodeId> = paragraph.children(&tree.arena).collect();
                for child in &children {
                    if *child == paragraph {
                        for inner_child in &inner {
                            id.insert_before(*inner_child, &mut tree.arena);
                        }
                    } else {
                        id.insert_before(*child, &mut tree.arena);
                    }
                }
                paragraph.detach(&mut tree.arena);
                id.detach(&mut tree.arena);
            }
            BoundaryShape::Block => {
                let error = tree.arena.new_node(Node::Error {
                    message: Some("inline call returned block-level output".to_string()),
                    content: source.to_string(),
                });
                id.insert_before(error, &mut tree.arena);
                id.detach(&mut tree.arena);
            }
        },
    }
}

fn unwrap_boundary(tree: &mut Tree, id: NodeId, children: &[NodeId]) {
    for child in children {
        id.insert_before(*child, &mut tree.arena);
    }
    id.detach(&mut tree.arena);
}
