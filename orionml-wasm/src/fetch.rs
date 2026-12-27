//! Async URL fetching for template loading.

#[cfg(target_arch = "wasm32")]
pub(super) async fn fetch_text(url: &str) -> Result<String, String> {
    use crate::convert::error_text;
    use js_sys::{Function, Promise, Reflect};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    let global = js_sys::global();
    let fetch = Reflect::get(&global, &JsValue::from_str("fetch"))
        .map_err(|error| format!("failed to access `fetch`: {}", error_text(&error)))?
        .dyn_into::<Function>()
        .map_err(|_| "`fetch` is not available in this environment".to_string())?;

    let promise = fetch
        .call1(&global, &JsValue::from_str(url))
        .map_err(|error| format!("failed to fetch `{url}`: {}", error_text(&error)))?
        .dyn_into::<Promise>()
        .map_err(|_| format!("failed to fetch `{url}`: `fetch` did not return a promise"))?;
    let response = JsFuture::from(promise)
        .await
        .map_err(|error| format!("failed to fetch `{url}`: {}", error_text(&error)))?;

    let ok = Reflect::get(&response, &JsValue::from_str("ok"))
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    if !ok {
        let status = Reflect::get(&response, &JsValue::from_str("status"))
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(0.0);
        return Err(format!("failed to fetch `{url}`: HTTP {status}"));
    }

    let text_method = Reflect::get(&response, &JsValue::from_str("text"))
        .map_err(|error| format!("failed to read `{url}`: {}", error_text(&error)))?
        .dyn_into::<Function>()
        .map_err(|_| format!("failed to read `{url}`: response has no `text()` method"))?;
    let text_promise = text_method
        .call0(&response)
        .map_err(|error| format!("failed to read `{url}`: {}", error_text(&error)))?
        .dyn_into::<Promise>()
        .map_err(|_| format!("failed to read `{url}`: `text()` did not return a promise"))?;
    let text_value = JsFuture::from(text_promise)
        .await
        .map_err(|error| format!("failed to read `{url}`: {}", error_text(&error)))?;
    text_value
        .as_string()
        .ok_or_else(|| format!("`{url}` did not return a text body"))
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) async fn fetch_text(_url: &str) -> Result<String, String> {
    Err("template URL loading is only available when compiled for wasm32".to_string())
}
