//! The exported `OrionParser` class.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use js_sys::Function;
use orionml::render::{RenderContext, Rendered};
use orionml::template::pages::{self, MemoryTemplates, TemplatePage, TemplatePages};
use orionml::{HostExpander, Parser};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

use crate::blocks::{JsHostExpander, valid_block_name};
use crate::convert::{error, get_prop, object_keys, rendered_to_js};
use crate::fetch::fetch_text;
use crate::links::{JsLinkResolver, LinkSource, parse_link_map};
use crate::templates::{JsTemplateResolver, parse_template_map, template_name_from_url};

#[wasm_bindgen]
pub struct OrionParser {
    parser: RefCell<Parser>,
    templates: RefCell<HashMap<String, TemplatePage>>,
    template_resolver: RefCell<Option<Arc<JsTemplateResolver>>>,
    links: RefCell<Option<LinkSource>>,
    max_render_depth: Cell<usize>,
}

impl Default for OrionParser {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl OrionParser {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            parser: RefCell::new(Parser::new()),
            templates: RefCell::new(HashMap::new()),
            template_resolver: RefCell::new(None),
            links: RefCell::new(None),
            max_render_depth: Cell::new(orionml::render::DEFAULT_MAX_RENDER_DEPTH),
        }
    }

    #[wasm_bindgen(js_name = defineVariable)]
    pub fn define_variable(&self, name: &str, value: &str) -> Result<(), JsValue> {
        self.parser
            .borrow_mut()
            .define_variable(name, value)
            .map_err(error)
    }

    #[wasm_bindgen(js_name = setMaxDepth)]
    pub fn set_max_depth(&self, depth: usize) {
        self.parser.borrow_mut().max_depth = depth;
    }

    #[wasm_bindgen(js_name = setMaxRenderDepth)]
    pub fn set_max_render_depth(&self, depth: usize) {
        self.max_render_depth.set(depth);
    }

    #[wasm_bindgen(js_name = setTemplates)]
    pub fn set_templates(&self, templates: JsValue) -> Result<(), JsValue> {
        let map = parse_template_map(&templates).map_err(error)?;
        *self.templates.borrow_mut() = map;
        self.rebuild_templates().map_err(error)
    }

    #[wasm_bindgen(js_name = layerTemplates)]
    pub fn layer_templates(&self, templates: JsValue) -> Result<(), JsValue> {
        let additions = parse_template_map(&templates).map_err(error)?;
        if additions.is_empty() {
            return Ok(());
        }
        self.templates.borrow_mut().extend(additions);
        self.rebuild_templates().map_err(error)
    }

    #[wasm_bindgen(js_name = setTemplateResolver)]
    pub fn set_template_resolver(&self, resolver: Option<Function>) -> Result<(), JsValue> {
        *self.template_resolver.borrow_mut() =
            resolver.map(|function| Arc::new(JsTemplateResolver::new(function)));
        self.rebuild_templates().map_err(error)
    }

    #[wasm_bindgen(js_name = addTemplateUrl)]
    pub async fn add_template_url(&self, name: String, url: String) -> Result<(), JsValue> {
        let normalized = pages::page_key(&name).ok_or_else(|| error("invalid template name"))?;
        let source = fetch_text(&url).await.map_err(error)?;
        self.templates
            .borrow_mut()
            .insert(normalized, TemplatePage::Ready(source));
        self.rebuild_templates().map_err(error)
    }

    #[wasm_bindgen(js_name = addTemplateFromUrl)]
    pub async fn add_template_from_url(&self, url: String) -> Result<String, JsValue> {
        let name = template_name_from_url(&url)
            .ok_or_else(|| error(format!("cannot derive template name from `{url}`")))?;
        let source = fetch_text(&url).await.map_err(error)?;
        self.templates
            .borrow_mut()
            .insert(name.clone(), TemplatePage::Ready(source));
        self.rebuild_templates().map_err(error)?;
        Ok(name)
    }

    #[wasm_bindgen(js_name = setLinks)]
    pub fn set_links(&self, links: JsValue) -> Result<(), JsValue> {
        let map = parse_link_map(&links).map_err(error)?;
        *self.links.borrow_mut() = if map.is_empty() {
            None
        } else {
            Some(LinkSource::Map(map))
        };
        Ok(())
    }

    #[wasm_bindgen(js_name = setLinkResolver)]
    pub fn set_link_resolver(&self, resolver: Option<Function>) {
        *self.links.borrow_mut() = resolver.map(LinkSource::Callback);
    }

    #[wasm_bindgen(js_name = registerBlock)]
    pub fn register_block(&self, name: &str, callback: Function) -> Result<(), JsValue> {
        if !valid_block_name(name) {
            return Err(error(format!("invalid block name `{name}`")));
        }
        let expander: Arc<dyn HostExpander> = Arc::new(JsHostExpander::new(callback));
        self.parser.borrow_mut().register_host(name, expander);
        Ok(())
    }

    #[wasm_bindgen(js_name = registerBlocks)]
    pub fn register_blocks(&self, blocks: JsValue) -> Result<(), JsValue> {
        if !blocks.is_object() {
            return Err(error("blocks must be an object mapping names to callbacks"));
        }
        let mut entries = Vec::new();
        for key in object_keys(&blocks).map_err(error)?.iter() {
            let name = key
                .as_string()
                .ok_or_else(|| error("block name must be a string"))?;
            if !valid_block_name(&name) {
                return Err(error(format!("invalid block name `{name}`")));
            }
            let raw = get_prop(&blocks, &name).unwrap_or(JsValue::UNDEFINED);
            let function = raw
                .dyn_into::<Function>()
                .map_err(|_| error(format!("block `{name}` callback must be a function")))?;
            entries.push((name, function));
        }
        for (name, function) in entries {
            let expander: Arc<dyn HostExpander> = Arc::new(JsHostExpander::new(function));
            self.parser.borrow_mut().register_host(name, expander);
        }
        Ok(())
    }

    #[wasm_bindgen(js_name = render)]
    pub fn render(&self, source: &str) -> JsValue {
        rendered_to_js(&self.render_rendered(source))
    }

    #[wasm_bindgen(js_name = renderHtml)]
    pub fn render_html(&self, source: &str) -> String {
        self.render_rendered(source).html_with_styles()
    }

    #[wasm_bindgen(js_name = renderWithAssets)]
    pub fn render_with_assets(&self, source: &str, prefix: &str) -> Result<JsValue, JsValue> {
        let rendered = self.render_rendered_with(source, Some(prefix.to_string()));
        Ok(rendered_to_js(&rendered))
    }
}

impl OrionParser {
    fn rebuild_templates(&self) -> Result<(), String> {
        let mut memory = MemoryTemplates::new();
        for (name, page) in self.templates.borrow().iter() {
            match page {
                TemplatePage::Ready(source) => {
                    memory.insert(name, source.clone());
                }
                TemplatePage::Unreadable { reason } => {
                    memory.insert_unreadable(name, reason.clone());
                }
            }
        }
        let mut source: TemplatePages = pages::stdlib_pages();
        if let Some(resolver) = self.template_resolver.borrow().clone() {
            let resolver_source: TemplatePages = resolver;
            source = pages::layer(resolver_source, source);
        }
        source = pages::layer(memory.into_pages(), source);
        self.parser.borrow_mut().set_templates(source);
        Ok(())
    }

    fn render_rendered(&self, source: &str) -> Rendered {
        self.render_rendered_with(source, None)
    }

    fn render_rendered_with(&self, source: &str, asset_prefix: Option<String>) -> Rendered {
        let parser = self.parser.borrow().clone();
        let links = self.links.borrow().clone();
        let resolver = links.map(JsLinkResolver::new);
        let mut context = RenderContext::new()
            .with_parser(parser.clone())
            .with_max_render_depth(self.max_render_depth.get());
        if let Some(prefix) = asset_prefix {
            context = context.with_asset_prefix(prefix);
        }
        if let Some(resolver) = resolver.as_ref() {
            context = context.with_links(resolver);
        }
        let tree = parser.parse(source);
        orionml::render::render_with(&tree, &context)
    }
}
