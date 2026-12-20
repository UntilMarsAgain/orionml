//! Media source resolution for `::image`, `::video` and `::audio`.
//!
//! Sources live in the block body and are one of:
//! - a data URI (`data:<mime>;base64,<payload>`);
//! - raw base64 with `encoding=base64`;
//! - a single-line URL or relative path.
//!
//! Validation is strict and never falls back from one form to another.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};

use crate::expand::ExpandContext;
use crate::sanitize::sanitize_svg;
use crate::syntax::call::CallHeader;

use super::media_common::raw_named;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sniffed {
    Png,
    Jpeg,
    Gif,
    Webp,
    Bmp,
    Ico,
    Avif,
    Svg,
    Mp4,
    Webm,
    Ogg,
    Mpeg,
    Wav,
    Flac,
    Aac,
}

impl Sniffed {
    fn mimes(self) -> &'static [&'static str] {
        match self {
            Sniffed::Png => &["image/png"],
            Sniffed::Jpeg => &["image/jpeg"],
            Sniffed::Gif => &["image/gif"],
            Sniffed::Webp => &["image/webp"],
            Sniffed::Bmp => &["image/bmp"],
            Sniffed::Ico => &["image/x-icon"],
            Sniffed::Avif => &["image/avif"],
            Sniffed::Svg => &["image/svg+xml"],
            Sniffed::Mp4 => &["video/mp4", "audio/mp4"],
            Sniffed::Webm => &["video/webm", "audio/webm"],
            Sniffed::Ogg => &["audio/ogg", "video/ogg"],
            Sniffed::Mpeg => &["audio/mpeg"],
            Sniffed::Wav => &["audio/wav"],
            Sniffed::Flac => &["audio/flac"],
            Sniffed::Aac => &["audio/aac"],
        }
    }

    fn detect_name(self) -> &'static str {
        match self {
            Sniffed::Png => "PNG",
            Sniffed::Jpeg => "JPEG",
            Sniffed::Gif => "GIF",
            Sniffed::Webp => "WebP",
            Sniffed::Bmp => "BMP",
            Sniffed::Ico => "ICO",
            Sniffed::Avif => "AVIF",
            Sniffed::Svg => "SVG",
            Sniffed::Mp4 => "MP4",
            Sniffed::Webm => "WebM",
            Sniffed::Ogg => "Ogg",
            Sniffed::Mpeg => "MPEG",
            Sniffed::Wav => "WAV",
            Sniffed::Flac => "FLAC",
            Sniffed::Aac => "AAC",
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

fn parse_data_uri(text: &str) -> Result<(String, String), String> {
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

fn decode_base64_text(text: &str) -> Result<Vec<u8>, String> {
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

fn encode_inline_source(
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

fn sniff(bytes: &[u8]) -> Option<Sniffed> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Some(Sniffed::Png);
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some(Sniffed::Jpeg);
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some(Sniffed::Gif);
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" {
        if &bytes[8..12] == b"WEBP" {
            return Some(Sniffed::Webp);
        }
        if &bytes[8..12] == b"WAVE" {
            return Some(Sniffed::Wav);
        }
    }
    if bytes.starts_with(b"BM") {
        return Some(Sniffed::Bmp);
    }
    if bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) {
        return Some(Sniffed::Ico);
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brand = &bytes[8..12];
        if brand == b"avif" || brand == b"avis" {
            return Some(Sniffed::Avif);
        }
        return Some(Sniffed::Mp4);
    }
    if bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        let window = &bytes[..bytes.len().min(64)];
        if window
            .windows(4)
            .any(|chunk| chunk.eq_ignore_ascii_case(b"webm"))
        {
            return Some(Sniffed::Webm);
        }
        return None;
    }
    if bytes.starts_with(b"OggS") {
        return Some(Sniffed::Ogg);
    }
    if bytes.starts_with(b"fLaC") {
        return Some(Sniffed::Flac);
    }
    if bytes.starts_with(b"ID3") {
        return Some(Sniffed::Mpeg);
    }
    if bytes.len() >= 2 && bytes[0] == 0xff && (bytes[1] & 0xf6) == 0xf0 {
        return Some(Sniffed::Aac);
    }
    if bytes.len() >= 2 && bytes[0] == 0xff && (bytes[1] & 0xe0) == 0xe0 && (bytes[1] & 0x06) != 0 {
        return Some(Sniffed::Mpeg);
    }
    if looks_like_svg(bytes) {
        return Some(Sniffed::Svg);
    }
    None
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    loop {
        if let Some(after) = rest.strip_prefix("<?xml") {
            let Some(end) = after.find("?>") else {
                return false;
            };
            rest = after[end + 2..].trim_start();
        } else if let Some(after) = rest.strip_prefix("<!--") {
            let Some(end) = after.find("-->") else {
                return false;
            };
            rest = after[end + 3..].trim_start();
        } else {
            break;
        }
    }
    let Some(head) = rest.get(..4) else {
        return false;
    };
    if !head.eq_ignore_ascii_case("<svg") {
        return false;
    }
    rest[4..]
        .chars()
        .next()
        .is_some_and(|ch| ch.is_whitespace() || matches!(ch, '>' | '/'))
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
