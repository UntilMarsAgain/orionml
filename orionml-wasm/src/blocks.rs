//! Host-defined block callbacks.

use std::fmt;

use js_sys::{Function, Object};
use orionml::{HostCall, HostExpander};
use wasm_bindgen::prelude::*;

use crate::convert::{error_text, get_prop, is_nullish, set_prop};

pub(super) struct JsHostExpander {
    function: Function,
}

impl JsHostExpander {
    pub(super) fn new(function: Function) -> Self {
        Self { function }
    }
}

impl fmt::Debug for JsHostExpander {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JsHostExpander")
    }
}

unsafe impl Send for JsHostExpander {}
unsafe impl Sync for JsHostExpander {}

impl HostExpander for JsHostExpander {
    fn expand(&self, call: &HostCall) -> Result<String, String> {
        let args = Object::new();
        for (key, value) in &call.args {
            set_prop(&args, key, &JsValue::from_str(value))?;
        }
        let payload = Object::new();
        set_prop(&payload, "name", &JsValue::from_str(&call.name))?;
        set_prop(&payload, "args", &args)?;
        set_prop(&payload, "body", &JsValue::from_str(&call.body))?;
        set_prop(&payload, "inline", &JsValue::from_bool(call.inline))?;
        match self.function.call1(&JsValue::NULL, &payload) {
            Ok(value) => {
                if let Some(source) = value.as_string() {
                    return Ok(source);
                }
                if let Some(source_value) = get_prop(&value, "source") {
                    if let Some(source) = source_value.as_string() {
                        return Ok(source);
                    }
                    if !is_nullish(&source_value) {
                        return Err(format!(
                            "host block `{}` result `source` must be a string",
                            call.name
                        ));
                    }
                }
                if is_nullish(&value) {
                    return Ok(String::new());
                }
                Err(format!(
                    "host block `{}` callback must return an OrionML source string",
                    call.name
                ))
            }
            Err(error) => Err(format!(
                "host block `{}` callback failed: {}",
                call.name,
                error_text(&error)
            )),
        }
    }
}

pub(super) fn valid_block_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first == '_' || first.is_alphabetic())
        && chars.all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-' | ':'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_names_match_call_syntax() {
        assert!(valid_block_name("badge"));
        assert!(valid_block_name("my-block"));
        assert!(!valid_block_name(""));
        assert!(!valid_block_name("bad name"));
        assert!(!valid_block_name("1badge"));
    }
}
