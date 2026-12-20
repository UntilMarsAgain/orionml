//! The expansion engine: breadth-first loop, node dispatch and tree
//! splicing. All tree mutations happen here.

use std::collections::VecDeque;
use std::sync::Arc;

use indextree::NodeId;

use crate::syntax::ast::{BlockKind, DiagnosticKind, Fragment, Node};
use crate::syntax::scope::{ExpansionEnv, Scope};
use crate::syntax::tree::Tree;

use super::blocks::{expand_block, expand_document, expand_natural};
use super::registry::ExpanderRegistry;

mod boundary;
mod context;
mod shape;

use boundary::align_template_boundaries;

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
