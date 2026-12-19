use super::*;

use indextree::NodeId;

use crate::syntax::ast::BlockKind::Natural;
use crate::syntax::ast::{BlockKind, Node};
use crate::syntax::tree::Tree;

use super::engine::{expand_node, replace};
use super::registry::ExpanderRegistry;

#[test]
fn document_expansion_splices_blocks_under_root() {
    let mut tree = Tree::build("one\n\ntwo\n".to_string());
    let registry = ExpanderRegistry::new();
    // Expanding the document node one level replaces it with its blocks.
    let document = tree.document;
    let produced = expand_node(&mut tree, document, &registry);
    assert_eq!(produced.len(), 2);

    // The blocks are now the root's children, in order; the document
    // node itself has been detached.
    let children: Vec<NodeId> = tree.root.children(&tree.arena).collect();
    assert_eq!(children, produced);
    assert_eq!(
        tree.arena.get(children[0]).map(|n| n.get()),
        Some(&Node::UnexpandedBlock {
            kind: Natural,
            content: "one\n".to_string(),
        })
    );
    assert_eq!(
        tree.arena.get(children[1]).map(|n| n.get()),
        Some(&Node::UnexpandedBlock {
            kind: Natural,
            content: "two\n".to_string(),
        })
    );
}

#[test]
fn replace_with_no_payloads_detaches_the_node() {
    let mut tree = Tree::build("x\n".to_string());
    let document = tree.document;
    let created = replace(&mut tree, document, Vec::new());
    assert!(created.is_empty());
    // The document was the root's only child: the root now has none.
    assert_eq!(tree.root.children(&tree.arena).count(), 0);
}

#[test]
fn call_blocks_dispatch_by_template_name() {
    fn expander(ctx: &ExpandContext) -> Vec<Node> {
        let node = ctx.arena.get(ctx.id).expect("node exists").get();
        let Node::UnexpandedBlock {
            kind: BlockKind::Call(header),
            content,
        } = node
        else {
            panic!("expected an unexpanded call block");
        };
        assert_eq!(header.name.as_str(), "custom");
        assert_eq!(header.args.len(), 1);
        assert_eq!(header.args[0].key.as_str(), "key");
        assert_eq!(header.args[0].value.as_deref(), Some("value"));
        vec![Node::UnsegmentedDocument {
            content: format!("expanded: {content}"),
        }]
    }

    let mut registry = ExpanderRegistry::new();
    registry.register("custom", expander);

    let mut tree = Tree::build("::custom key=value:\n  body\n".to_string());
    // One level: the document becomes a single call block.
    let document = tree.document;
    let blocks = expand_node(&mut tree, document, &registry);
    assert_eq!(blocks.len(), 1);

    // One more level: the call block dispatches to the registered expander
    // for `custom`.
    let produced = expand_node(&mut tree, blocks[0], &registry);
    assert_eq!(produced.len(), 1);
    let children: Vec<NodeId> = tree.root.children(&tree.arena).collect();
    assert_eq!(children, produced);
    assert_eq!(
        tree.arena.get(produced[0]).map(|n| n.get()),
        Some(&Node::UnsegmentedDocument {
            content: "expanded: ::custom key=value:\n  body\n".to_string(),
        })
    );
}

#[test]
fn later_registration_overrides_an_earlier_one() {
    fn internal(_ctx: &ExpandContext) -> Vec<Node> {
        vec![Node::UnsegmentedDocument {
            content: "internal".to_string(),
        }]
    }
    fn external(_ctx: &ExpandContext) -> Vec<Node> {
        vec![Node::UnsegmentedDocument {
            content: "external".to_string(),
        }]
    }

    // Simulates the meta-block registration order: an internal expander is
    // registered first, then an external caller overrides the same name.
    let mut registry = ExpanderRegistry::new();
    registry.register("template", internal);
    registry.register("template", external);

    let mut tree = Tree::build("::template:".to_string());
    let document = tree.document;
    let blocks = expand_node(&mut tree, document, &registry);
    let produced = expand_node(&mut tree, blocks[0], &registry);

    assert_eq!(
        tree.arena.get(produced[0]).map(|n| n.get()),
        Some(&Node::UnsegmentedDocument {
            content: "external".to_string(),
        })
    );
}

#[test]
fn expand_tree_dispatches_through_the_given_registry() {
    fn consume(_ctx: &ExpandContext) -> Vec<Node> {
        Vec::new()
    }

    let mut registry = ExpanderRegistry::new();
    registry.register("custom", consume);

    let mut tree = Tree::build("::custom:\n".to_string());
    expand_tree(&mut tree, &registry, DEFAULT_MAX_DEPTH);
    assert_eq!(tree.root.children(&tree.arena).count(), 0);
}

#[test]
fn unregistered_template_names_produce_error_nodes_with_block_source() {
    let mut tree = Tree::build("::mystery key=value:\n  body\n".to_string());
    expand_tree(&mut tree, &ExpanderRegistry::new(), DEFAULT_MAX_DEPTH);

    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Error {
            message: Some("no expander registered for template `mystery`".to_string()),
            content: "::mystery key=value:\n  body\n".to_string(),
        }]
    );
}

#[test]
fn error_meta_template_produces_error_node_with_block_source() {
    let mut tree = Tree::build("::error:\n  detail\n".to_string());
    expand_tree(&mut tree, &ExpanderRegistry::new(), DEFAULT_MAX_DEPTH);

    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Error {
            message: None,
            content: "::error:\n  detail\n".to_string(),
        }]
    );
}

#[test]
fn error_meta_template_uses_the_message_argument() {
    let mut tree = Tree::build("::error message=\"something went wrong\":\n".to_string());
    expand_tree(&mut tree, &ExpanderRegistry::new(), DEFAULT_MAX_DEPTH);

    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Error {
            message: Some("something went wrong".to_string()),
            content: "::error message=\"something went wrong\":\n".to_string(),
        }]
    );
}

#[test]
fn unregistered_templates_go_through_the_error_meta_block() {
    fn replacement(ctx: &ExpandContext) -> Vec<Node> {
        let Node::UnexpandedBlock {
            kind: BlockKind::Call(header),
            ..
        } = ctx.arena.get(ctx.id).expect("node exists").get()
        else {
            panic!("expected an unexpanded call block");
        };
        assert_eq!(header.name.as_str(), "error");
        assert_eq!(header.args[0].key.as_str(), "message");
        vec![Node::Error {
            message: header.args[0].value.clone(),
            content: "replaced".to_string(),
        }]
    }

    let mut registry = ExpanderRegistry::new();
    registry.register("error", replacement);
    let mut tree = Tree::build("::mystery:\n".to_string());
    expand_tree(&mut tree, &registry, DEFAULT_MAX_DEPTH);

    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Error {
            message: Some("no expander registered for template `mystery`".to_string()),
            content: "replaced".to_string(),
        }]
    );
}
