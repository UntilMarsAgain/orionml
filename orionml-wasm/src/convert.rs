//! JavaScript value helpers and render-result conversion.

use js_sys::{Array, Object, Reflect};
use orionml::render::{Asset, AssetKind, Rendered};
use wasm_bindgen::prelude::*;

pub(super) fn error(message: impl Into<String>) -> JsValue {
    JsValue::from_str(&message.into())
}

pub(super) fn error_text(error: &JsValue) -> String {
    error
        .as_string()
        .or_else(|| get_prop(error, "message").and_then(|value| value.as_string()))
        .unwrap_or_else(|| format!("{error:?}"))
}

pub(super) fn get_prop(value: &JsValue, key: &str) -> Option<JsValue> {
    if !value.is_object() {
        return None;
    }
    Reflect::get(value, &JsValue::from_str(key))
        .ok()
        .filter(|value| !value.is_undefined())
}

pub(super) fn is_nullish(value: &JsValue) -> bool {
    value.is_null() || value.is_undefined()
}

pub(super) fn set_prop(target: &JsValue, key: &str, value: &JsValue) -> Result<(), String> {
    Reflect::set(target, &JsValue::from_str(key), value)
        .map(|_| ())
        .map_err(|error| error_text(&error))
}

pub(super) fn object_keys(value: &JsValue) -> Result<Array, String> {
    if !value.is_object() {
        return Err("expected an object".to_string());
    }
    Reflect::own_keys(value).map_err(|error| error_text(&error))
}

#[cfg(target_arch = "wasm32")]
pub(super) fn log_error(context: &str, error: &JsValue) {
    web_sys::console::error_1(&JsValue::from_str(&format!(
        "orionml: {context}: {}",
        error_text(error)
    )));
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn log_error(_context: &str, _error: &JsValue) {}

fn asset_kind_str(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Css => "css",
        AssetKind::Js => "js",
    }
}

fn asset_to_js(asset: &Asset) -> JsValue {
    let object = Object::new();
    let _ = set_prop(
        &object,
        "kind",
        &JsValue::from_str(asset_kind_str(asset.kind)),
    );
    let _ = set_prop(&object, "hash", &JsValue::from_str(&asset.hash));
    let _ = set_prop(&object, "content", &JsValue::from_str(&asset.content));
    let _ = set_prop(&object, "fileName", &JsValue::from_str(&asset.file_name()));
    object.into()
}

pub(super) fn rendered_to_js(rendered: &Rendered) -> JsValue {
    let object = Object::new();
    let _ = set_prop(&object, "html", &JsValue::from_str(&rendered.html));
    let _ = set_prop(
        &object,
        "htmlWithStyles",
        &JsValue::from_str(&rendered.html_with_styles()),
    );

    let styles = Array::new();
    for style in &rendered.styles {
        styles.push(&JsValue::from_str(style));
    }
    let _ = set_prop(&object, "styles", &styles);

    let scripts = Array::new();
    for script in &rendered.scripts {
        scripts.push(&JsValue::from_str(script));
    }
    let _ = set_prop(&object, "scripts", &scripts);

    let assets = Array::new();
    for asset in &rendered.assets {
        assets.push(&asset_to_js(asset));
    }
    let _ = set_prop(&object, "assets", &assets);

    let outline = Array::new();
    for heading in &rendered.outline {
        let item = Object::new();
        let _ = set_prop(&item, "level", &JsValue::from_f64(f64::from(heading.level)));
        let _ = set_prop(&item, "text", &JsValue::from_str(&heading.text));
        let id = match &heading.id {
            Some(id) => JsValue::from_str(id),
            None => JsValue::NULL,
        };
        let _ = set_prop(&item, "id", &id);
        outline.push(&item);
    }
    let _ = set_prop(&object, "outline", &outline);

    let features = Object::new();
    let _ = set_prop(
        &features,
        "highlight",
        &JsValue::from_bool(rendered.features.highlight),
    );
    let _ = set_prop(
        &features,
        "math",
        &JsValue::from_bool(rendered.features.math),
    );
    let _ = set_prop(
        &features,
        "mermaid",
        &JsValue::from_bool(rendered.features.mermaid),
    );
    let _ = set_prop(
        &features,
        "icons",
        &JsValue::from_bool(rendered.features.icons),
    );
    let _ = set_prop(&object, "features", &features);

    let problems = Object::new();
    let _ = set_prop(
        &problems,
        "unknown",
        &JsValue::from_f64(rendered.problems.unknown as f64),
    );
    let _ = set_prop(
        &problems,
        "misused",
        &JsValue::from_f64(rendered.problems.misused as f64),
    );
    let _ = set_prop(&object, "problems", &problems);

    object.into()
}
