use super::*;
use crate::syntax::ast::DiagnosticKind;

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
        vec![&Node::Diagnostic {
            kind: DiagnosticKind::Unknown,
            name: Some("mystery".to_string()),
            params: vec![("key".to_string(), "value".to_string())],
            why: String::new(),
            content: Some("::mystery key=value:\n  body\n".to_string()),
        }]
    );
}

#[test]
fn problem_meta_template_produces_error_node_without_echoing_body() {
    let mut tree =
        Tree::build("::problem name=sample why=\"something went wrong\":\n  detail\n".to_string());
    expand_tree(&mut tree, &ExpanderRegistry::new(), DEFAULT_MAX_DEPTH);

    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Diagnostic {
            kind: DiagnosticKind::Misused,
            name: Some("sample".to_string()),
            params: Vec::new(),
            why: "something went wrong".to_string(),
            content: None,
        }]
    );
}

#[test]
fn problem_meta_template_falls_back_to_its_name() {
    let mut tree = Tree::build("::problem name=sample:\n".to_string());
    expand_tree(&mut tree, &ExpanderRegistry::new(), DEFAULT_MAX_DEPTH);

    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Diagnostic {
            kind: DiagnosticKind::Misused,
            name: Some("sample".to_string()),
            params: Vec::new(),
            why: String::new(),
            content: None,
        }]
    );
}

#[test]
fn unregistered_templates_do_not_route_through_problem() {
    fn replacement(_ctx: &ExpandContext) -> Vec<Node> {
        vec![Node::Error {
            message: Some("overridden".to_string()),
            content: "replaced".to_string(),
        }]
    }

    let mut registry = ExpanderRegistry::new();
    registry.register("problem", replacement);
    let mut tree = Tree::build("::mystery:\n".to_string());
    expand_tree(&mut tree, &registry, DEFAULT_MAX_DEPTH);

    let children: Vec<&Node> = tree
        .root
        .children(&tree.arena)
        .map(|id| tree.arena.get(id).expect("node exists").get())
        .collect();
    assert_eq!(
        children,
        vec![&Node::Diagnostic {
            kind: DiagnosticKind::Unknown,
            name: Some("mystery".to_string()),
            params: Vec::new(),
            why: String::new(),
            content: Some("::mystery:\n".to_string()),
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
        Some(&Node::Diagnostic {
            kind: DiagnosticKind::Unknown,
            name: Some("missing".to_string()),
            params: Vec::new(),
            why: String::new(),
            content: Some("body".to_string()),
        })
    );
}

#[test]
fn inline_problem_meta_template_produces_error() {
    let mut tree = Tree::build("::problem[why=\"oops\"]{detail}".to_string());
    expand_tree(&mut tree, &ExpanderRegistry::new(), DEFAULT_MAX_DEPTH);

    let blocks: Vec<NodeId> = tree.root.children(&tree.arena).collect();
    assert_eq!(blocks.len(), 1);
    let paragraph = blocks[0];
    let inline: Vec<NodeId> = paragraph.children(&tree.arena).collect();
    assert_eq!(inline.len(), 1);
    assert_eq!(
        tree.arena.get(inline[0]).map(|n| n.get()),
        Some(&Node::Diagnostic {
            kind: DiagnosticKind::Misused,
            name: None,
            params: Vec::new(),
            why: "oops".to_string(),
            content: None,
        })
    );
}
