//! Content sniffing for inline media payloads.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sniffed {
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
    pub(super) fn mimes(self) -> &'static [&'static str] {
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

    pub(super) fn detect_name(self) -> &'static str {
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

pub(super) fn sniff(bytes: &[u8]) -> Option<Sniffed> {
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
