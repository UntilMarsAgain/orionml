//! Template maps, synchronous resolvers, and URL-based loading.

use std::collections::HashMap;
use std::fmt;

use js_sys::Function;
use orionml::template::pages::{self, TemplatePage, TemplateSource};
use wasm_bindgen::prelude::*;

use crate::convert::{error_text, get_prop, is_nullish, log_error, object_keys};

fn parse_template_page(value: &JsValue) -> Result<Option<TemplatePage>, String> {
    if is_nullish(value) {
        return Ok(None);
    }
    if let Some(source) = value.as_string() {
        return Ok(Some(TemplatePage::Ready(source)));
    }
    if value.is_object() {
        if let Some(source_value) = get_prop(value, "source")
            && !is_nullish(&source_value)
        {
            let Some(source) = source_value.as_string() else {
                return Err("template `source` must be a string".to_string());
            };
            return Ok(Some(TemplatePage::Ready(source)));
        }
        for key in ["unreadable", "error", "reason"] {
            if let Some(reason_value) = get_prop(value, key)
                && !is_nullish(&reason_value)
            {
                let Some(reason) = reason_value.as_string() else {
                    return Err(format!("template `{key}` must be a string"));
                };
                return Ok(Some(TemplatePage::Unreadable { reason }));
            }
        }
        return Err(
            "template value must be a string, an object with `source` or `unreadable`/`error`/`reason`, or null"
                .to_string(),
        );
    }
    Err("template value must be a string, an object, or null".to_string())
}

pub(super) fn parse_template_map(value: &JsValue) -> Result<HashMap<String, TemplatePage>, String> {
    if is_nullish(value) {
        return Ok(HashMap::new());
    }
    if !value.is_object() {
        return Err("templates must be an object mapping names to source strings".to_string());
    }
    let mut map = HashMap::new();
    for key in object_keys(value)?.iter() {
        let raw_name = key
            .as_string()
            .ok_or_else(|| "template name must be a string".to_string())?;
        let Some(name) = pages::page_key(&raw_name) else {
            return Err(format!("invalid template name `{raw_name}`"));
        };
        let raw = get_prop(value, &raw_name).unwrap_or(JsValue::UNDEFINED);
        if let Some(page) = parse_template_page(&raw)? {
            map.insert(name, page);
        }
    }
    Ok(map)
}

pub(super) struct JsTemplateResolver {
    function: Function,
}

impl JsTemplateResolver {
    pub(super) fn new(function: Function) -> Self {
        Self { function }
    }
}

impl fmt::Debug for JsTemplateResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JsTemplateResolver")
    }
}

// `js_sys::Function` is a main-thread JS reference; wasm32-unknown-unknown is
// single-threaded, matching the synchronous render pipeline.
unsafe impl Send for JsTemplateResolver {}
unsafe impl Sync for JsTemplateResolver {}

impl TemplateSource for JsTemplateResolver {
    fn page(&self, name: &str) -> Option<TemplatePage> {
        match self
            .function
            .call1(&JsValue::NULL, &JsValue::from_str(name))
        {
            Ok(value) => match parse_template_page(&value) {
                Ok(page) => page,
                Err(message) => Some(TemplatePage::Unreadable { reason: message }),
            },
            Err(error) => {
                log_error("template resolver callback", &error);
                Some(TemplatePage::Unreadable {
                    reason: error_text(&error),
                })
            }
        }
    }
}

pub(super) fn template_name_from_url(url: &str) -> Option<String> {
    let without_query = url.split(['?', '#']).next().unwrap_or(url);
    if without_query.ends_with('/') {
        return None;
    }
    let segment = without_query.rsplit('/').next()?;
    let segment = segment
        .strip_suffix(".orionml")
        .or_else(|| segment.strip_suffix(".md"))
        .unwrap_or(segment);
    pages::page_key(segment)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_template_names_from_urls() {
        assert_eq!(
            template_name_from_url("https://example.com/templates/card.orionml?raw=1"),
            Some("card".to_string())
        );
        assert_eq!(
            template_name_from_url("https://example.com/templates/alert.md#top"),
            Some("alert".to_string())
        );
        assert_eq!(
            template_name_from_url("Template:Card"),
            Some("card".to_string())
        );
        assert_eq!(template_name_from_url("https://example.com/"), None);
    }
}
