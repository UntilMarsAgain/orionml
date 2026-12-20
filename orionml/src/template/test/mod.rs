use crate::render::render as render_report;
use crate::render::render_html;
use crate::template::pages::{MemoryTemplates, TemplatePage};
use crate::{Parser, parse};

fn render(source: &str) -> String {
    render_html(&parse(source))
}

mod meta;
mod pages;
mod standard;
