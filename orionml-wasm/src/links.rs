//! Link resolver maps and JavaScript callbacks.

use std::collections::HashMap;

use js_sys::Function;
use orionml::render::{LinkResolver, ResolvedLink};
use wasm_bindgen::prelude::*;

use crate::convert::{get_prop, is_nullish, log_error, object_keys};

#[derive(Clone, Debug)]
pub(super) struct LinkInfo {
    url: String,
    attributes: Vec<(String, String)>,
}

fn parse_attributes(value: &JsValue) -> Result<Vec<(String, String)>, String> {
    if !value.is_object() {
        return Err("`attributes` must be an object".to_string());
    }
    let mut attributes = Vec::new();
    for key in object_keys(value)?.iter() {
        let key = key
            .as_string()
            .ok_or_else(|| "attribute name must be a string".to_string())?;
        let raw = get_prop(value, &key).unwrap_or(JsValue::UNDEFINED);
        let Some(text) = raw.as_string() else {
            return Err(format!("attribute `{key}` value must be a string"));
        };
        attributes.push((key, text));
    }
    Ok(attributes)
}

fn parse_link_info(value: &JsValue) -> Result<Option<LinkInfo>, String> {
    if is_nullish(value) || value.as_bool() == Some(false) {
        return Ok(None);
    }
    if let Some(url) = value.as_string() {
        return Ok(Some(LinkInfo {
            url,
            attributes: Vec::new(),
        }));
    }
    if value.is_object() {
        let Some(url_value) = get_prop(value, "url") else {
            return Err("link object requires a string `url` property".to_string());
        };
        let Some(url) = url_value.as_string() else {
            return Err("link `url` must be a string".to_string());
        };
        let attributes = match get_prop(value, "attributes") {
            Some(attributes) if !is_nullish(&attributes) => parse_attributes(&attributes)?,
            _ => Vec::new(),
        };
        return Ok(Some(LinkInfo { url, attributes }));
    }
    Err("link must be a URL string, an object, or null".to_string())
}

pub(super) fn parse_link_map(value: &JsValue) -> Result<HashMap<String, LinkInfo>, String> {
    if is_nullish(value) {
        return Ok(HashMap::new());
    }
    if !value.is_object() {
        return Err("links must be an object mapping targets to URLs/objects".to_string());
    }
    let mut map = HashMap::new();
    for key in object_keys(value)?.iter() {
        let target = key
            .as_string()
            .ok_or_else(|| "link target must be a string".to_string())?;
        let raw = get_prop(value, &target).unwrap_or(JsValue::UNDEFINED);
        if let Some(info) = parse_link_info(&raw)? {
            map.insert(target, info);
        }
    }
    Ok(map)
}

#[derive(Clone)]
pub(super) enum LinkSource {
    Map(HashMap<String, LinkInfo>),
    Callback(Function),
}

pub(super) struct JsLinkResolver {
    pub(super) source: LinkSource,
}

impl LinkResolver for JsLinkResolver {
    fn resolve(&self, target: &str) -> Option<ResolvedLink> {
        let info = match &self.source {
            LinkSource::Map(map) => map.get(target).cloned()?,
            LinkSource::Callback(function) => {
                match function.call1(&JsValue::NULL, &JsValue::from_str(target)) {
                    Ok(value) => match parse_link_info(&value) {
                        Ok(Some(info)) => info,
                        Ok(None) => return None,
                        Err(message) => {
                            log_error("link resolver", &JsValue::from_str(&message));
                            return None;
                        }
                    },
                    Err(error) => {
                        log_error("link resolver callback", &error);
                        return None;
                    }
                }
            }
        };
        let mut link = ResolvedLink::link(info.url);
        for (key, value) in info.attributes {
            link = link.attribute(key, value);
        }
        Some(link)
    }
}

impl JsLinkResolver {
    pub(super) fn new(source: LinkSource) -> Self {
        Self { source }
    }
}
