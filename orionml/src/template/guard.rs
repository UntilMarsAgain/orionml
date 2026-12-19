//! `::guard`: transactional subtree expansion.
//!
//! The expander keeps a `Guard` node around its body. After the BFS expansion
//! completes, [`collapse_guards`] removes guards with clean subtrees and
//! collapses guards containing any error into a single error node.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};
use crate::syntax::tree::Tree;

use super::args::{self, call_parts};

pub(super) fn expand_guard(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _expected)) = call_parts(ctx) else {
        return Vec::new();
    };
    if let Some(arg) = header.args.first() {
        return args::error_fragments(format!(
            "`::guard` does not accept parameters (got `{}`)",
            arg.key
        ));
    }
    vec![Fragment::new(
        Node::Guard,
        vec![Fragment::leaf(Node::UnsegmentedDocument { content: body })],
    )]
}

#[derive(Clone)]
struct ErrorInfo {
    message: Option<String>,
    content: String,
}

/// Collapses all `Guard` nodes in the expanded tree.
pub(crate) fn collapse_guards(tree: &mut Tree) {
    let root = tree.root;
    process_children(tree, root);
}

fn process_children(tree: &mut Tree, parent: indextree::NodeId) -> Option<ErrorInfo> {
    let mut first = None;
    let children: Vec<indextree::NodeId> = parent.children(&tree.arena).collect();
    for child in children {
        if tree.arena.get(child).is_none() {
            continue;
        }
        if let Some(info) = process_node(tree, child) {
            if first.is_none() {
                first = Some(info);
            }
        }
    }
    first
}

fn process_node(tree: &mut Tree, id: indextree::NodeId) -> Option<ErrorInfo> {
    let is_guard = matches!(tree.arena.get(id).map(|node| node.get()), Some(Node::Guard));
    let own_error = match tree.arena.get(id).map(|node| node.get()) {
        Some(Node::Error { message, content }) => Some(ErrorInfo {
            message: message.clone(),
            content: content.clone(),
        }),
        _ => None,
    };
    let child_error = process_children(tree, id);
    if is_guard {
        if let Some(info) = child_error {
            collapse_guard(tree, id, info.clone());
            Some(info)
        } else {
            unwrap_guard(tree, id);
            None
        }
    } else if own_error.is_some() {
        own_error
    } else {
        child_error
    }
}

fn collapse_guard(tree: &mut Tree, guard_id: indextree::NodeId, info: ErrorInfo) {
    let children: Vec<indextree::NodeId> = guard_id.children(&tree.arena).collect();
    for child in children {
        child.detach(&mut tree.arena);
    }
    let error_id = tree.arena.new_node(Node::Error {
        message: info.message,
        content: info.content,
    });
    guard_id.insert_before(error_id, &mut tree.arena);
    guard_id.detach(&mut tree.arena);
}

fn unwrap_guard(tree: &mut Tree, guard_id: indextree::NodeId) {
    let children: Vec<indextree::NodeId> = guard_id.children(&tree.arena).collect();
    for child in children {
        guard_id.insert_before(child, &mut tree.arena);
    }
    guard_id.detach(&mut tree.arena);
}
