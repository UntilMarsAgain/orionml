use super::*;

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
