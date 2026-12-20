//! Inline media payload parsing: data URIs, base64 and MIME validation.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};

use crate::sanitize::sanitize_svg;

use super::sniff::sniff;
use super::{MediaKind, normalize_mime};

pub(super) fn parse_data_uri(text: &str) -> Result<(String, String), String> {
    let rest = &text[5..];
    let (header, payload) = rest
        .split_once(',')
        .ok_or_else(|| "data URI is missing a comma".to_string())?;
    let mut parts = header.split(';');
    let mime_raw = parts.next().unwrap_or("").trim();
    if mime_raw.is_empty() {
        return Err("data URI is missing a MIME type".to_string());
    }
    let mime = normalize_mime(mime_raw)?;
    let mut saw_base64 = false;
    for part in parts {
        let part = part.trim();
        if part.eq_ignore_ascii_case("base64") {
            if saw_base64 {
                return Err("data URI declares base64 more than once".to_string());
            }
            saw_base64 = true;
        } else if part.eq_ignore_ascii_case("charset=utf-8") {
            // Accepted for SVG data URIs; the base64 payload is UTF-8 decoded
            // later as usual.
        } else if part.is_empty() {
            return Err("data URI contains an empty parameter segment".to_string());
        } else {
            return Err(format!("data URI parameter `{part}` is not supported"));
        }
    }
    if !saw_base64 {
        return Err("data URI only supports the ;base64 form".to_string());
    }
    Ok((mime, payload.to_string()))
}

pub(super) fn decode_base64_text(text: &str) -> Result<Vec<u8>, String> {
    let cleaned: String = text
        .chars()
        .filter(|ch| !ch.is_ascii_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Err("base64 body is empty".to_string());
    }
    let bytes = match STANDARD.decode(&cleaned) {
        Ok(bytes) => bytes,
        Err(_) => {
            let no_pad = cleaned.trim_end_matches('=');
            if no_pad.is_empty() {
                return Err("base64 body is empty".to_string());
            }
            STANDARD_NO_PAD.decode(no_pad).map_err(|_| {
                "invalid base64 content (only standard base64 characters are supported)".to_string()
            })?
        }
    };
    if bytes.is_empty() {
        return Err("base64 body is empty".to_string());
    }
    Ok(bytes)
}

pub(super) fn encode_inline_source(
    kind: MediaKind,
    bytes: Vec<u8>,
    declared_mime: Option<&str>,
    id_prefix: &str,
) -> Result<String, String> {
    let detected = sniff(&bytes);
    let mime = match declared_mime {
        Some(declared) => {
            if !kind.allows_mime(declared) {
                return Err(format!(
                    "{} does not support MIME type `{declared}`",
                    kind.label()
                ));
            }
            let Some(detected) = detected else {
                return Err(format!(
                    "could not detect the inline {} format",
                    kind.label()
                ));
            };
            if !detected.mimes().contains(&declared) {
                return Err(format!(
                    "declared MIME `{declared}` does not match the content (detected {})",
                    detected.detect_name()
                ));
            }
            declared.to_string()
        }
        None => {
            let Some(detected) = detected else {
                return Err(format!(
                    "could not detect a {} format in the base64 payload",
                    kind.label()
                ));
            };
            let Some(mime) = detected
                .mimes()
                .iter()
                .copied()
                .find(|mime| kind.allows_mime(mime))
            else {
                return Err(format!(
                    "base64 contains {} content, which is not a supported {}",
                    detected.detect_name(),
                    kind.label()
                ));
            };
            mime.to_string()
        }
    };

    if mime == "image/svg+xml" {
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| "SVG content is not valid UTF-8 text".to_string())?;
        let sanitized = sanitize_svg(text, id_prefix, &[])?;
        return Ok(format!(
            "data:image/svg+xml;base64,{}",
            STANDARD.encode(sanitized.as_bytes())
        ));
    }

    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}
