//! Resource types collected while rendering.

use super::format::{escape_attribute, escape_text};

/// The kind of a page resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetKind {
    /// Stylesheet content.
    Css,
    /// Script content.
    Js,
}

impl AssetKind {
    /// File extension used for linked assets.
    pub fn extension(self) -> &'static str {
        match self {
            AssetKind::Css => "css",
            AssetKind::Js => "js",
        }
    }
}

/// One resource collected during rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    /// Resource kind.
    pub kind: AssetKind,
    /// Stable FNV-1a content hash.
    pub hash: String,
    /// Resource content (CSS source or escaped JavaScript).
    pub content: String,
}

impl Asset {
    /// Suggested file name: `orionml-{hash}.{css|js}`.
    pub fn file_name(&self) -> String {
        file_name(self.kind, &self.hash)
    }
}

/// How collected resources are emitted.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AssetMode {
    /// Inline resources into the rendered fragment (default).
    #[default]
    Inline,
    /// Emit links to resource files and return their contents in `assets`.
    Linked {
        /// URL prefix for links, relative to the current page.
        prefix: String,
    },
}

/// How often a deferred script is mounted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssetPolicy {
    /// Re-mount on every activation (default).
    #[default]
    EveryActivation,
    /// Mount once per page.
    Once,
}

/// Result of registering a CSS or JS resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetUse {
    /// First use in inline mode: content belongs in the page.
    Inline(String),
    /// First use in linked mode: use this URL.
    Linked(String),
    /// Inside a variant scope: write a deferred `<template>` placeholder.
    Deferred(DeferredAsset),
    /// Already registered; nothing new to emit.
    Duplicate,
}

/// A resource bound to a variant group option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeferredAsset {
    group: String,
    value: String,
    kind: AssetKind,
    key: String,
    href: Option<String>,
    content: String,
    policy: AssetPolicy,
}

impl DeferredAsset {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        group: String,
        value: String,
        kind: AssetKind,
        key: String,
        href: Option<String>,
        content: String,
        policy: AssetPolicy,
    ) -> Self {
        Self {
            group,
            value,
            kind,
            key,
            href,
            content,
            policy,
        }
    }

    /// Renders the lazy `<template data-orionml-asset=...>` placeholder.
    pub fn html(&self) -> String {
        let kind = self.kind.extension();
        let mut out = String::with_capacity(self.content.len() + 160);
        out.push_str("<template data-orionml-asset=\"");
        out.push_str(kind);
        out.push_str("\" data-orionml-group=\"");
        out.push_str(&escape_attribute(&self.group));
        out.push_str("\" data-orionml-value=\"");
        out.push_str(&escape_attribute(&self.value));
        out.push_str("\" data-orionml-key=\"");
        out.push_str(&escape_attribute(&self.key));
        out.push_str("\" data-orionml-version=\"");
        out.push_str(&escape_attribute(crate::VERSION));
        out.push_str("\" data-orionml-runtime-kind=\"asset\"");
        if let Some(href) = &self.href {
            out.push_str(" data-orionml-href=\"");
            out.push_str(&escape_attribute(href));
            out.push('"');
        }
        if self.policy == AssetPolicy::Once {
            out.push_str(" data-orionml-once=\"once\"");
        }
        out.push('>');
        if self.href.is_none() {
            out.push_str(&escape_text(&self.content));
        }
        out.push_str("</template>");
        out
    }

    /// Variant group ID.
    pub fn group(&self) -> &str {
        &self.group
    }

    /// Variant option value.
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Resource kind.
    pub fn kind(&self) -> AssetKind {
        self.kind
    }

    /// Stable key `{group}:{value}:{ext}:{hash}`.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Activation policy.
    pub fn policy(&self) -> AssetPolicy {
        self.policy
    }
}

/// FNV-1a 64-bit content hash formatted as 16 lowercase hex digits.
pub(crate) fn content_hash(content: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in content.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn file_name(kind: AssetKind, hash: &str) -> String {
    format!("orionml-{hash}.{}", kind.extension())
}

pub(crate) fn asset_link(prefix: &str, kind: AssetKind, hash: &str) -> String {
    format!("{}/{}", prefix.trim_end_matches('/'), file_name(kind, hash))
}

pub(crate) fn inline_script_tag(content: &str) -> String {
    format!(
        "<script class=\"orionml-js\" data-orionml-version=\"{}\" data-orionml-mode=\"inline\" data-orionml-runtime-kind=\"asset\">\n{}\n</script>\n",
        escape_attribute(crate::VERSION),
        content
    )
}

pub(crate) fn linked_script_tag(url: &str) -> String {
    format!(
        "<script src=\"{}\" class=\"orionml-js\" data-orionml-version=\"{}\" data-orionml-mode=\"linked\" data-orionml-runtime-kind=\"asset\"></script>\n",
        escape_attribute(url),
        escape_attribute(crate::VERSION)
    )
}

#[cfg(test)]
mod tests {
    use super::{AssetKind, DeferredAsset, content_hash};
    use crate::render::AssetPolicy;

    #[test]
    fn content_hash_is_stable_and_sixteen_hex_digits() {
        assert_eq!(content_hash("a{}"), content_hash("a{}"));
        assert_ne!(content_hash("a{}"), content_hash("b{}"));
        assert_eq!(content_hash("a{}").len(), 16);
    }

    #[test]
    fn deferred_placeholder_escapes_text_and_attributes() {
        let asset = DeferredAsset::new(
            "tabs-1".to_string(),
            "0".to_string(),
            AssetKind::Js,
            "tabs-1:0:js:abc".to_string(),
            None,
            "if (a < b && c > d) {}".to_string(),
            AssetPolicy::Once,
        );
        let html = asset.html();
        assert!(html.contains("data-orionml-asset=\"js\""), "{html}");
        assert!(html.contains("data-orionml-group=\"tabs-1\""), "{html}");
        assert!(html.contains("data-orionml-value=\"0\""), "{html}");
        assert!(
            html.contains("data-orionml-key=\"tabs-1:0:js:abc\""),
            "{html}"
        );
        assert!(html.contains("data-orionml-version="), "{html}");
        assert!(html.contains("data-orionml-once=\"once\""), "{html}");
        assert!(
            html.contains("if (a &lt; b &amp;&amp; c &gt; d) {}"),
            "{html}"
        );
    }
}
