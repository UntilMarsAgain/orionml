//! Diagram, formula and demo preview blocks.

use crate::expand::ExpandContext;
use crate::syntax::ast::{Fragment, Node};

use super::super::super::args::{self, call_parts};
use super::error;

pub(crate) fn expand_mermaid(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    if let Err(message) = args::reject_args(header, "mermaid") {
        return error(ctx, header, message, &body);
    }
    let source = body.trim();
    if source.is_empty() {
        return error(
            ctx,
            header,
            "no diagram found: add a Mermaid definition",
            &body,
        );
    }
    vec![Fragment::leaf(Node::Mermaid {
        source: source.to_string(),
    })]
}

pub(crate) fn expand_math(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    if let Err(message) = args::reject_args(header, "math") {
        return error(ctx, header, message, &body);
    }
    let tex = body.trim();
    if tex.is_empty() {
        return error(ctx, header, "no formula found: add some TeX", &body);
    }
    vec![Fragment::leaf(Node::MathBlock {
        tex: tex.to_string(),
    })]
}

pub(crate) fn expand_demo(ctx: &ExpandContext) -> Vec<Fragment> {
    let Some((header, body, _)) = call_parts(ctx) else {
        return Vec::new();
    };
    let body = body.trim_end().to_string();
    if let Err(message) = args::reject_args(header, "demo") {
        return error(ctx, header, message, &body);
    }
    if body.trim().is_empty() {
        return error(
            ctx,
            header,
            "empty body: ::demo needs something to demonstrate",
            &body,
        );
    }
    vec![Fragment::leaf(Node::Demo { content: body })]
}
