use super::*;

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
    let produced = expand_node_with_env(&mut tree, document, &registry, &env);
    assert_eq!(produced.len(), 1);
    let (natural, natural_env) = &produced[0];

    let produced = expand_node_with_env(&mut tree, *natural, &registry, natural_env);
    assert_eq!(produced.len(), 1);
    let (document, literal_env) = &produced[0];
    assert!(!literal_env.recognize_placeholders);
    assert_eq!(literal_env.scope, env.scope);

    let produced = expand_node_with_env(&mut tree, *document, &registry, literal_env);
    assert_eq!(produced.len(), 1);
    let (natural, natural_env) = &produced[0];

    let produced = expand_node_with_env(&mut tree, *natural, &registry, natural_env);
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
    let produced = expand_node_with_env(&mut tree, document, &registry, &b_env);
    assert_eq!(produced.len(), 1);
    let (b_call, b_call_env) = &produced[0];

    let produced = expand_node_with_env(&mut tree, *b_call, &registry, b_call_env);
    assert_eq!(produced.len(), 1);
    let (template_document, template_env) = &produced[0];

    let produced = expand_node_with_env(&mut tree, *template_document, &registry, template_env);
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
