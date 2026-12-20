//! The expansion engine: breadth-first loop, node dispatch and tree
//! splicing. All tree mutations happen here.

use std::collections::VecDeque;
use std::sync::Arc;

use indextree::NodeId;

use crate::syntax::ast::{BlockKind, DiagnosticKind, ExpansionShape, Fragment, Node};
use crate::syntax::scope::{ExpansionEnv, Scope};
use crate::syntax::tree::Tree;

use super::blocks::{expand_block, expand_document, expand_natural};
use super::registry::ExpanderRegistry;

mod context;
mod shape;

pub use context::ExpandContext;
pub(super) use shape::align_result;

/// The default maximum expansion depth.
pub const DEFAULT_MAX_DEPTH: usize = 64;

/// Expands the tree breadth-first until no unexpanded nodes remain, using
/// a fresh registry with the built-in meta-blocks and the default depth
/// limit ([`DEFAULT_MAX_DEPTH`]).
pub fn expand(tree: &mut Tree) {
    let registry = ExpanderRegistry::new();
    expand_tree(tree, &registry, DEFAULT_MAX_DEPTH);
}

/// Expands the tree breadth-first using `registry` and `max_depth`.
///
/// Each queued node carries its expansion depth and its captured lexical
/// environment: the document node starts at depth 0 with the root
/// environment, and every expansion produces nodes one level deeper.
/// Nodes at depth `>= max_depth` are left unexpanded.
pub(crate) fn expand_tree(tree: &mut Tree, registry: &ExpanderRegistry, max_depth: usize) {
    expand_tree_with_env(tree, registry, max_depth, &ExpansionEnv::root());
}

/// Expands the tree breadth-first starting from `env` at the root document
/// node.
pub(crate) fn expand_tree_with_env(
    tree: &mut Tree,
    registry: &ExpanderRegistry,
    max_depth: usize,
    env: &Arc<ExpansionEnv>,
) {
    let mut queue: VecDeque<(NodeId, usize, Arc<ExpansionEnv>)> = VecDeque::new();
    // The whole source starts out as a single unsegmented document node;
    // it is the seed of the queue.
    queue.push_back((tree.document, 0, env.clone()));

    while let Some((id, depth, env)) = queue.pop_front() {
        if depth >= max_depth {
            if env.scope.in_template() {
                let why = format!(
                    "block nesting exceeds {max_depth} layers (is a template calling itself?)"
                );
                let diagnostic = match tree.arena.get(id).map(|node| node.get()) {
                    Some(Node::UnexpandedBlock {
                        kind: BlockKind::Call(_),
                        ..
                    }) => {
                        let ctx = ExpandContext {
                            arena: &tree.arena,
                            id,
                            registry,
                            env: &env,
                        };
                        crate::template::call_diagnostic(&ctx, DiagnosticKind::Misused, why, None)
                    }
                    _ => Fragment::leaf(Node::Diagnostic {
                        kind: DiagnosticKind::Misused,
                        name: env.scope.template_name().map(str::to_string),
                        params: Vec::new(),
                        why,
                        content: None,
                    }),
                };
                replace_with_env(tree, id, vec![diagnostic], &env);
            }
            // Depth limit reached: leave non-template nodes unexpanded.
            continue;
        }
        let produced = expand_node_with_env(tree, id, registry, &env);
        for (child, child_env) in produced {
            queue.push_back((child, depth + 1, child_env));
        }
    }

    align_template_boundaries(tree);
    crate::template::collapse_guards(tree);
}

/// Expands a single node one level under the root environment.
///
/// Kept as a convenience wrapper for tests; returns only the created ids.
#[cfg(test)]
pub(super) fn expand_node(tree: &mut Tree, id: NodeId, registry: &ExpanderRegistry) -> Vec<NodeId> {
    let env = ExpansionEnv::root();
    expand_node_with_env(tree, id, registry, &env)
        .into_iter()
        .map(|(created, _)| created)
        .collect()
}

/// Expands a single node one level under `env`, returning every created node
/// paired with the environment it captured.
pub(super) fn expand_node_with_env(
    tree: &mut Tree,
    id: NodeId,
    registry: &ExpanderRegistry,
    env: &Arc<ExpansionEnv>,
) -> Vec<(NodeId, Arc<ExpansionEnv>)> {
    let Some(node) = tree.arena.get(id) else {
        // The node was removed from the arena: nothing to expand.
        return Vec::new();
    };

    let ctx = ExpandContext {
        arena: &tree.arena,
        id,
        registry,
        env,
    };

    // Dispatch by kind: the expander only reads the tree and returns the
    // payloads of the replacement nodes.
    let produced: Vec<Fragment> = match node.get() {
        Node::UnsegmentedDocument { .. } => expand_document(&ctx),
        Node::UnexpandedBlock {
            kind: BlockKind::Natural,
            expected,
            content,
        } => {
            let produced = expand_natural(&ctx);
            align_result(produced, *expected, content)
        }
        Node::UnexpandedBlock {
            expected, content, ..
        } => {
            let produced = expand_block(&ctx);
            align_result(produced, *expected, content)
        }
        // The root is structural, an error node is terminal, and the inline
        // nodes (paragraph and inline subtree) are final: none is expanded
        // or replaced.
        _ => return Vec::new(),
    };

    replace_with_env(tree, id, produced, env)
}

/// Replaces `id` with the produced fragments under the root environment.
///
/// Convenience wrapper for tests; returns only the created ids.
#[cfg(test)]
pub(super) fn replace(tree: &mut Tree, id: NodeId, produced: Vec<Fragment>) -> Vec<NodeId> {
    let env = ExpansionEnv::root();
    replace_with_env(tree, id, produced, &env)
        .into_iter()
        .map(|(created, _)| created)
        .collect()
}

/// Replaces `id` with the produced fragments, in order, and returns every
/// newly created node paired with the environment it captured.
///
/// A fragment's explicit [`Fragment::env`] overrides the inherited
/// environment for that fragment and its descendants. Unbound references in
/// call argument values are bound to the effective scope as the node is
/// materialized.
fn replace_with_env(
    tree: &mut Tree,
    id: NodeId,
    produced: Vec<Fragment>,
    default_env: &Arc<ExpansionEnv>,
) -> Vec<(NodeId, Arc<ExpansionEnv>)> {
    let mut created = Vec::with_capacity(produced.len());
    for fragment in produced {
        let Fragment {
            mut node,
            children,
            env,
        } = fragment;
        let node_env = env.unwrap_or_else(|| default_env.clone());
        bind_node_values(&mut node, &node_env.scope);
        let new_id = tree.arena.new_node(node);
        id.insert_before(new_id, &mut tree.arena);
        created.push((new_id, node_env.clone()));
        append_children_with_env(tree, new_id, children, &node_env, &mut created);
    }
    id.detach(&mut tree.arena);
    created
}

/// Attaches child fragments under `parent`, recursively tracking envs.
fn append_children_with_env(
    tree: &mut Tree,
    parent: NodeId,
    children: Vec<Fragment>,
    parent_env: &Arc<ExpansionEnv>,
    created: &mut Vec<(NodeId, Arc<ExpansionEnv>)>,
) {
    for child in children {
        let Fragment {
            mut node,
            children,
            env,
        } = child;
        let child_env = env.unwrap_or_else(|| parent_env.clone());
        bind_node_values(&mut node, &child_env.scope);
        let child_id = tree.arena.new_node(node);
        parent.append(child_id, &mut tree.arena);
        created.push((child_id, child_env.clone()));
        append_children_with_env(tree, child_id, children, &child_env, created);
    }
}

/// Captures `scope` for unbound placeholder references in a node's payload.
fn bind_node_values(node: &mut Node, scope: &Arc<Scope>) {
    if let Node::UnexpandedBlock {
        kind: BlockKind::Call(header),
        ..
    } = node
    {
        for arg in &mut header.args {
            if let Some(value) = &mut arg.value {
                value.bind_scope(scope);
            }
        }
    }
}

/// Aligns template page boundary nodes after the whole template subtree has
/// been expanded. Boundaries are processed bottom-up so nested template calls
/// are classified after their own output has been aligned.
fn align_template_boundaries(tree: &mut Tree) {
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
            | Node::Image { .. }
            | Node::Svg { .. }
            | Node::Runtime { .. }
            | Node::WikiLink { .. }
            | Node::Math { .. }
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
