//! Shared URL validation and normalization helpers.
//!
//! Different output paths allow different scheme policies, but all of them
//! parse the scheme the same way: whitespace and control characters are
//! ignored before checking the scheme, matching browser URL parsing.

fn compact(value: &str) -> String {
    value
        .chars()
        .filter(|ch| !ch.is_whitespace() && !ch.is_control())
        .collect()
}

/// Extracts a lowercase scheme from `value`, or `None` for relative URLs.
fn scheme(value: &str) -> Option<String> {
    let probe = compact(value);
    let (scheme, _) = probe.split_once(':')?;
    if scheme.contains(['/', '?', '#']) {
        return None;
    }
    Some(scheme.to_ascii_lowercase())
}

/// Rejects script-capable and data schemes. This is used for links, images,
/// and source URLs where relative and custom safe schemes are permitted.
pub(crate) fn is_safe_link_url(value: &str) -> bool {
    !matches!(
        scheme(value).as_deref(),
        Some("javascript" | "vbscript" | "data")
    )
}

/// Only allows relative URLs plus `http` and `https` (media sources).
pub(crate) fn is_safe_http_url(value: &str) -> bool {
    matches!(scheme(value).as_deref(), None | Some("http" | "https"))
}

/// Allows relative URLs plus `http`, `https` and `mailto` (sanitized HTML).
pub(crate) fn is_safe_html_url(value: &str) -> bool {
    matches!(
        scheme(value).as_deref(),
        None | Some("http" | "https" | "mailto")
    )
}

/// Percent-encodes non-ASCII characters, spaces and control characters in a
/// URL, keeping existing `%XX` sequences untouched.
pub(crate) fn normalize_url(url: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";

    fn push_percent(out: &mut String, byte: u8) {
        out.push('%');
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }

    let bytes = url.as_bytes();
    let mut out = String::with_capacity(url.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            out.push_str(&url[i..i + 3]);
            i += 3;
            continue;
        }
        if byte.is_ascii_control() || byte == b' ' {
            push_percent(&mut out, byte);
            i += 1;
            continue;
        }
        if byte.is_ascii() {
            out.push(byte as char);
            i += 1;
            continue;
        }
        let ch = url[i..].chars().next().expect("valid UTF-8");
        let mut buffer = [0u8; 4];
        for encoded in ch.encode_utf8(&mut buffer).as_bytes() {
            push_percent(&mut out, *encoded);
        }
        i += ch.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheme_checks_ignore_whitespace_and_control_characters() {
        assert!(is_safe_link_url("https://example.com/a"));
        assert!(is_safe_link_url("/relative"));
        assert!(is_safe_link_url("a/b:c"));
        assert!(is_safe_link_url("ftp://example.com/a"));
        assert!(!is_safe_link_url("javascript:alert(1)"));
        assert!(!is_safe_link_url("java\nscript:alert(1)"));
        assert!(!is_safe_link_url(" data:text/html,x"));
        assert!(!is_safe_link_url("vbscript:msgbox(1)"));
        assert!(!is_safe_http_url("ftp://example.com/a"));
        assert!(is_safe_http_url("//cdn.example.com/a"));
        assert!(is_safe_html_url("mailto:user@example.com"));
        assert!(!is_safe_html_url("ftp://example.com/a"));
    }

    #[test]
    fn normalize_url_percent_encodes_without_double_encoding() {
        assert_eq!(
            normalize_url("/中文 路径"),
            "/%E4%B8%AD%E6%96%87%20%E8%B7%AF%E5%BE%84"
        );
        assert_eq!(normalize_url("/a%2Fb"), "/a%2Fb");
    }
}
