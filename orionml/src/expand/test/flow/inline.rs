use super::*;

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
