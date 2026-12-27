use super::{LinkResolver, RenderContext, ResolvedLink, render_html, render_html_with};
use crate::parse;
use crate::render::{AssetKind, render as render_report, render_with};

fn render(source: &str) -> String {
    render_html(&parse(source))
}

mod admonitions;
mod alerts;
mod blocks;
mod code;
mod footnotes;
mod html;
mod inline;
mod media;
mod references;
mod resources;
mod svg;
mod tasks;
