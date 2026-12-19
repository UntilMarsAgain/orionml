use super::*;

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
