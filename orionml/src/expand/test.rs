use super::*;

use indextree::NodeId;

use crate::syntax::ast::BlockKind::Natural;
use crate::syntax::ast::{BlockKind, ExpansionShape, Fragment, Node};
use crate::syntax::scope::{ExpansionEnv, Scope, Value};
use crate::syntax::tree::Tree;

use super::engine::{expand_node, replace};
use super::registry::ExpanderRegistry;
use super::shape::align_result;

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
            expected: ExpansionShape::Block,
        })
    );
    assert_eq!(
        tree.arena.get(children[1]).map(|n| n.get()),
        Some(&Node::UnexpandedBlock {
            kind: Natural,
            content: "two\n".to_string(),
            expected: ExpansionShape::Block,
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
            expected,
        } = node
        else {
            panic!("expected an unexpanded call block");
        };
        assert_eq!(*expected, ExpansionShape::Block);
        assert_eq!(header.name.as_str(), "custom");
        assert_eq!(header.args.len(), 1);
        assert_eq!(header.args[0].key.as_str(), "key");
        assert_eq!(header.args[0].value, Some(Value::text("value")));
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
fn natural_block_expands_into_paragraph_with_inline_children() {
    let mut tree = Tree::build("*hi*".to_string());
    expand_tree(&mut tree, &ExpanderRegistry::new(), DEFAULT_MAX_DEPTH);

    let blocks: Vec<NodeId> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    let paragraph = blocks[0];
    assert_eq!(
        tree.arena.get(paragraph).map(|n| n.get()),
        Some(&Node::Paragraph)
    );

    let inline: Vec<NodeId> = paragraph.children(&tree.arena).collect();
    assert_eq!(inline.len(), 1);
    let emphasis = inline[0];
    assert_eq!(
        tree.arena.get(emphasis).map(|n| n.get()),
        Some(&Node::Emphasis)
    );

    let content: Vec<NodeId> = emphasis.children(&tree.arena).collect();
    assert_eq!(content.len(), 1);
    assert_eq!(
        tree.arena.get(content[0]).map(|n| n.get()),
        Some(&Node::Text {
            content: "hi".to_string(),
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
            message: header.args[0]
                .value
                .as_ref()
                .and_then(|value| value.resolve(&ctx.env.scope).ok()),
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

#[test]
fn block_expected_inline_result_is_wrapped_in_paragraph() {
    fn inline_expander(_ctx: &ExpandContext) -> Vec<Node> {
        vec![Node::Text {
            content: "hello".to_string(),
        }]
    }

    let mut registry = ExpanderRegistry::new();
    registry.register("inline_result", inline_expander);
    let mut tree = Tree::build("::inline_result:".to_string());
    expand_tree(&mut tree, &registry, DEFAULT_MAX_DEPTH);

    let blocks: Vec<NodeId> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    assert_eq!(
        tree.arena.get(blocks[0]).map(|n| n.get()),
        Some(&Node::Paragraph)
    );
    let children: Vec<NodeId> = blocks[0].children(&tree.arena).collect();
    assert_eq!(children.len(), 1);
    assert_eq!(
        tree.arena.get(children[0]).map(|n| n.get()),
        Some(&Node::Text {
            content: "hello".to_string(),
        })
    );
}

#[test]
fn inline_call_expands_inside_its_paragraph() {
    fn custom(ctx: &ExpandContext) -> Vec<Node> {
        let node = ctx.arena.get(ctx.id).expect("node exists").get();
        let Node::UnexpandedBlock {
            kind: BlockKind::Call(header),
            content,
            expected,
        } = node
        else {
            panic!("expected an unexpanded call block");
        };
        assert_eq!(header.name.as_str(), "custom");
        assert_eq!(content, "body");
        assert_eq!(*expected, ExpansionShape::Inline);
        vec![Node::Text {
            content: "X".to_string(),
        }]
    }

    let mut registry = ExpanderRegistry::new();
    registry.register("custom", custom);
    let mut tree = Tree::build("a ::custom[]{body} b".to_string());
    expand_tree(&mut tree, &registry, DEFAULT_MAX_DEPTH);

    let blocks: Vec<NodeId> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    let paragraph = blocks[0];
    assert_eq!(
        tree.arena.get(paragraph).map(|n| n.get()),
        Some(&Node::Paragraph)
    );
    let inline: Vec<NodeId> = paragraph.children(&tree.arena).collect();
    assert_eq!(inline.len(), 3);
    assert_eq!(
        tree.arena.get(inline[0]).map(|n| n.get()),
        Some(&Node::Text {
            content: "a ".to_string(),
        })
    );
    assert_eq!(
        tree.arena.get(inline[1]).map(|n| n.get()),
        Some(&Node::Text {
            content: "X".to_string(),
        })
    );
    assert_eq!(
        tree.arena.get(inline[2]).map(|n| n.get()),
        Some(&Node::Text {
            content: " b".to_string(),
        })
    );
}

#[test]
fn inline_call_with_block_result_becomes_error() {
    fn blocky(_ctx: &ExpandContext) -> Vec<Node> {
        vec![Node::UnsegmentedDocument {
            content: "block".to_string(),
        }]
    }

    let mut registry = ExpanderRegistry::new();
    registry.register("blocky", blocky);
    let mut tree = Tree::build("before ::blocky[]{body} after".to_string());
    expand_tree(&mut tree, &registry, DEFAULT_MAX_DEPTH);

    let blocks: Vec<NodeId> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    let paragraph = blocks[0];
    let inline: Vec<NodeId> = paragraph.children(&tree.arena).collect();
    assert_eq!(inline.len(), 3);
    assert_eq!(
        tree.arena.get(inline[1]).map(|n| n.get()),
        Some(&Node::Error {
            message: Some("inline call returned block-level output".to_string()),
            content: "body".to_string(),
        })
    );
}

#[test]
fn unregistered_inline_call_becomes_error() {
    let mut tree = Tree::build("::missing[]{body}\n".to_string());
    expand_tree(&mut tree, &ExpanderRegistry::new(), DEFAULT_MAX_DEPTH);

    let blocks: Vec<NodeId> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    let paragraph = blocks[0];
    assert_eq!(
        tree.arena.get(paragraph).map(|n| n.get()),
        Some(&Node::Paragraph)
    );
    let inline: Vec<NodeId> = paragraph.children(&tree.arena).collect();
    assert_eq!(inline.len(), 1);
    assert_eq!(
        tree.arena.get(inline[0]).map(|n| n.get()),
        Some(&Node::Error {
            message: Some("no expander registered for template `missing`".to_string()),
            content: "body".to_string(),
        })
    );
}

#[test]
fn inline_error_meta_template_produces_error() {
    let mut tree = Tree::build("::error[message=\"oops\"]{detail}".to_string());
    expand_tree(&mut tree, &ExpanderRegistry::new(), DEFAULT_MAX_DEPTH);

    let blocks: Vec<NodeId> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    let paragraph = blocks[0];
    let inline: Vec<NodeId> = paragraph.children(&tree.arena).collect();
    assert_eq!(inline.len(), 1);
    assert_eq!(
        tree.arena.get(inline[0]).map(|n| n.get()),
        Some(&Node::Error {
            message: Some("oops".to_string()),
            content: "detail".to_string(),
        })
    );
}

#[test]
fn alignment_unwraps_a_single_paragraph() {
    let paragraph = Fragment::new(
        Node::Paragraph,
        vec![Fragment::leaf(Node::Text {
            content: "x".to_string(),
        })],
    );
    let aligned = align_result(vec![paragraph], ExpansionShape::Inline, "");
    assert_eq!(
        aligned,
        vec![Fragment::leaf(Node::Text {
            content: "x".to_string(),
        })]
    );
}

#[test]
fn alignment_unwraps_a_paragraph_without_descending() {
    let child = Fragment::leaf(Node::UnsegmentedDocument {
        content: "block".to_string(),
    });
    let paragraph = Fragment::new(Node::Paragraph, vec![child.clone()]);
    let aligned = align_result(vec![paragraph], ExpansionShape::Inline, "src");
    assert_eq!(aligned, vec![child]);
}

#[test]
fn sole_placeholder_injects_block_source_without_rescanning() {
    let scope = Scope::new(
        "T",
        ExpansionShape::Block,
        vec![(
            "content".to_string(),
            Value::text("before {{missing}} after"),
        )],
        Value::text(""),
        None,
    )
    .expect("valid scope");
    let env = ExpansionEnv::new(scope, true);
    let registry = ExpanderRegistry::new();
    let mut tree = Tree::build("{{content}}\n".to_string());

    let document = tree.document;
    let produced = super::engine::expand_node_with_env(&mut tree, document, &registry, &env);
    assert_eq!(produced.len(), 1);
    let (natural, natural_env) = &produced[0];

    let produced = super::engine::expand_node_with_env(&mut tree, *natural, &registry, natural_env);
    assert_eq!(produced.len(), 1);
    let (document, literal_env) = &produced[0];
    assert!(!literal_env.recognize_placeholders);
    assert_eq!(literal_env.scope, env.scope);

    let produced =
        super::engine::expand_node_with_env(&mut tree, *document, &registry, literal_env);
    assert_eq!(produced.len(), 1);
    let (natural, natural_env) = &produced[0];

    let produced = super::engine::expand_node_with_env(&mut tree, *natural, &registry, natural_env);
    assert_eq!(produced.len(), 2);
    let (paragraph, _) = &produced[0];
    assert_eq!(
        tree.arena.get(*paragraph).map(|node| node.get()),
        Some(&Node::Paragraph)
    );
    let children: Vec<&Node> = paragraph
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Text {
            content: "before {{missing}} after".to_string()
        }]
    );
}

#[test]
fn template_calls_pass_references_bound_to_the_template_scope() {
    fn b_template(_ctx: &ExpandContext) -> Vec<Node> {
        vec![Node::UnsegmentedDocument {
            content: "::C key2={{key1}} body={{body}}:\n".to_string(),
        }]
    }

    let root = Scope::root();
    let b_scope = Scope::new(
        "B",
        ExpansionShape::Block,
        vec![("key1".to_string(), Value::text("from-b"))],
        Value::text("body-from-b"),
        Some(root),
    )
    .expect("valid scope");
    let b_env = ExpansionEnv::new(b_scope.clone(), true);

    let mut registry = ExpanderRegistry::new();
    registry.register("B", b_template);

    let mut tree = Tree::build("::B:\n".to_string());
    let document = tree.document;
    let produced = super::engine::expand_node_with_env(&mut tree, document, &registry, &b_env);
    assert_eq!(produced.len(), 1);
    let (b_call, b_call_env) = &produced[0];

    let produced = super::engine::expand_node_with_env(&mut tree, *b_call, &registry, b_call_env);
    assert_eq!(produced.len(), 1);
    let (template_document, template_env) = &produced[0];

    let produced =
        super::engine::expand_node_with_env(&mut tree, *template_document, &registry, template_env);
    assert_eq!(produced.len(), 1);
    let (c_call, _) = &produced[0];

    let Node::UnexpandedBlock {
        kind: BlockKind::Call(header),
        ..
    } = tree.arena.get(*c_call).expect("node exists").get()
    else {
        panic!("expected a call block");
    };

    // C's child scope shadows B's variables; references captured for the C
    // call must still resolve through B's scope.
    let c_scope = Scope::new(
        "C",
        ExpansionShape::Block,
        vec![("key1".to_string(), Value::text("from-c"))],
        Value::text("body-from-c"),
        Some(b_scope),
    )
    .expect("valid scope");

    let key2 = header.arg_value("key2").expect("key2 argument");
    assert!(matches!(key2, Value::Ref { name, scope: Some(_), .. } if name == "key1"));
    assert_eq!(key2.resolve(&c_scope).unwrap(), "from-b");
    assert_eq!(
        header.arg_value("body").unwrap().resolve(&c_scope).unwrap(),
        "body-from-b"
    );
}

#[test]
fn error_output_is_accepted_in_both_shapes() {
    let error = Fragment::leaf(Node::Error {
        message: Some("broken".to_string()),
        content: "source".to_string(),
    });
    assert_eq!(
        align_result(vec![error.clone()], ExpansionShape::Block, "source"),
        vec![error.clone()]
    );
    assert_eq!(
        align_result(vec![error.clone()], ExpansionShape::Inline, "source"),
        vec![error]
    );
}

#[test]
fn alignment_unwrapping_preserves_the_paragraph_environment() {
    let env = ExpansionEnv::new(
        Scope::new(
            "T",
            ExpansionShape::Block,
            vec![("x".to_string(), Value::text("from-template"))],
            Value::text(""),
            None,
        )
        .expect("valid scope"),
        true,
    );
    let paragraph = Fragment::new(
        Node::Paragraph,
        vec![Fragment::leaf(Node::Text {
            content: "x".to_string(),
        })],
    )
    .with_env(env.clone());
    let aligned = align_result(vec![paragraph], ExpansionShape::Inline, "");
    assert_eq!(aligned.len(), 1);
    assert_eq!(aligned[0].env, Some(env));
}
