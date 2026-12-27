//! WebAssembly / browser bindings for OrionML.
//!
//! Exposes an [`OrionParser`] class plus convenience `render` / `renderHtml`
//! functions. Host callbacks are synchronous JavaScript functions; template
//! sources are complete OrionML documents supplied through maps, callbacks or
//! fetched from URLs.

mod blocks;
mod convert;
mod fetch;
mod links;
mod parser;
mod templates;
mod typescript;

pub use parser::OrionParser;

use wasm_bindgen::prelude::*;

/// Renders OrionML source with a default parser and returns the structured
/// render result as a JavaScript object.
#[wasm_bindgen]
pub fn render(source: &str) -> JsValue {
    OrionParser::new().render(source)
}

/// Renders OrionML source with a default parser and returns HTML with collected
/// page styles embedded.
#[wasm_bindgen(js_name = renderHtml)]
pub fn render_html(source: &str) -> String {
    OrionParser::new().render_html(source)
}

/// Returns the OrionML library version.
#[wasm_bindgen]
pub fn version() -> String {
    orionml::VERSION.to_string()
}

/// Returns the default OrionML stylesheet.
#[wasm_bindgen(js_name = defaultCss)]
pub fn default_css() -> String {
    orionml::assets::DEFAULT_CSS.to_string()
}

/// Returns the default OrionML browser script.
#[wasm_bindgen(js_name = defaultJs)]
pub fn default_js() -> String {
    orionml::assets::DEFAULT_JS.to_string()
}
