//! Media source resolution for `::image`, `::video` and `::audio`.
//!
//! Sources live in the block body and are one of:
//! - a data URI (`data:<mime>;base64,<payload>`);
//! - raw base64 with `encoding=base64`;
//! - a single-line URL or relative path.
//!
//! Validation is strict and never falls back from one form to another.

use crate::expand::ExpandContext;
use crate::syntax::call::CallHeader;

use super::media_common::raw_named;
use inline::{decode_base64_text, encode_inline_source, parse_data_uri};

mod inline;
mod sniff;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MediaKind {
    Image,
    Video,
    Audio,
}

impl MediaKind {
    fn label(self) -> &'static str {
        match self {
            MediaKind::Image => "image",
            MediaKind::Video => "video",
            MediaKind::Audio => "audio",
        }
    }

    fn source_word(self) -> &'static str {
        match self {
            MediaKind::Image => "image source",
            MediaKind::Video => "video source",
            MediaKind::Audio => "audio source",
        }
    }

    fn allows_mime(self, mime: &str) -> bool {
        match self {
            MediaKind::Image => matches!(
                mime,
                "image/png"
                    | "image/jpeg"
                    | "image/gif"
                    | "image/webp"
                    | "image/avif"
                    | "image/bmp"
                    | "image/x-icon"
                    | "image/svg+xml"
            ),
            MediaKind::Video => matches!(mime, "video/mp4" | "video/webm" | "video/ogg"),
            MediaKind::Audio => matches!(
                mime,
                "audio/mpeg"
                    | "audio/ogg"
                    | "audio/wav"
                    | "audio/flac"
                    | "audio/aac"
                    | "audio/mp4"
                    | "audio/webm"
            ),
        }
    }
}

pub(super) fn resolve_media_source(
    ctx: &ExpandContext,
    header: &CallHeader,
    kind: MediaKind,
    body: &str,
    id_prefix: &str,
) -> Result<String, String> {
    if super::super::args::named_arg(header, "src").is_some() {
        return Err(format!(
            "`src=` was removed: write the {} directly in the block body (URL, data URI, or encoding=base64)",
            kind.source_word()
        ));
    }

    let encoding = raw_named(ctx, header, "encoding")?;
    let mime_arg = raw_named(ctx, header, "mime")?;
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Err(format!(
            "missing {}: write a URL, data:<mime>;base64,... or encoding=base64 in the block body",
            kind.source_word()
        ));
    }

    let is_base64 = match encoding.as_deref().map(str::trim) {
        None => false,
        Some(value) if value.eq_ignore_ascii_case("base64") => true,
        Some(other) => {
            return Err(format!("encoding= only supports base64, got `{other}`"));
        }
    };
    let declared_mime = match mime_arg {
        Some(value) if value.trim().is_empty() => {
            return Err("mime= cannot be empty".to_string());
        }
        Some(value) => Some(normalize_mime(value.trim())?),
        None => None,
    };
    if !is_base64 && declared_mime.is_some() {
        return Err("mime= can only be used with encoding=base64".to_string());
    }

    if is_base64 {
        if trimmed
            .get(..5)
            .is_some_and(|head| head.eq_ignore_ascii_case("data:"))
        {
            return Err(
                "do not combine a data URI with encoding=base64; write data:<mime>;base64,... directly"
                    .to_string(),
            );
        }
        let bytes = decode_base64_text(trimmed)?;
        return encode_inline_source(kind, bytes, declared_mime.as_deref(), id_prefix);
    }

    if trimmed
        .get(..5)
        .is_some_and(|head| head.eq_ignore_ascii_case("data:"))
    {
        let (mime, payload) = parse_data_uri(trimmed)?;
        let bytes = decode_base64_text(&payload)?;
        return encode_inline_source(kind, bytes, Some(&mime), id_prefix);
    }

    if trimmed.starts_with('<') {
        if kind == MediaKind::Image {
            return Err(
                "raw SVG must use the ::svg meta-template; ::image only accepts URLs, data URIs, or encoding=base64"
                    .to_string(),
            );
        }
        return Err(format!(
            "{} body is not a valid URL, data URI, or base64 payload",
            kind.label()
        ));
    }

    if trimmed.contains(['\n', '\r']) {
        return Err(format!(
            "{} body must be a single-line URL; use data: or encoding=base64 for multi-line content",
            kind.label()
        ));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(format!(
            "{} URL cannot contain control characters",
            kind.label()
        ));
    }
    if !safe_url(trimmed) {
        return Err(format!(
            "{} URL uses a disallowed scheme (only relative paths, http://, and https:// are allowed)",
            kind.label()
        ));
    }
    Ok(trimmed.to_string())
}

fn normalize_mime(value: &str) -> Result<String, String> {
    let mime = value.trim().to_ascii_lowercase();
    let Some((kind, subtype)) = mime.split_once('/') else {
        return Err(format!(
            "mime= must be a complete type/subtype, got `{value}`"
        ));
    };
    if kind.is_empty()
        || subtype.is_empty()
        || !mime
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '+' | '-' | '.'))
    {
        return Err(format!("invalid mime= value: `{value}`"));
    }
    Ok(mime)
}

fn safe_url(value: &str) -> bool {
    let probe: String = value
        .chars()
        .filter(|ch| !ch.is_whitespace() && !ch.is_control())
        .collect();
    if probe
        .get(..5)
        .is_some_and(|head| head.eq_ignore_ascii_case("data:"))
    {
        return false;
    }
    let Some((scheme, _)) = probe.split_once(':') else {
        return true;
    };
    if scheme.contains(['/', '?', '#']) {
        return true;
    }
    matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https")
}
