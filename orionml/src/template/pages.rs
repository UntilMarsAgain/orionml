//! Template pages: named OrionML source fragments embedded at compile time.
//!
//! A template page is looked up only after native blocks and meta-templates
//! have been checked, so built-ins cannot be shadowed. Callers can layer
//! their own [`TemplateSource`] above the embedded standard library.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

use include_dir::{Dir, include_dir};

/// Prefix stripped from template page names (ASCII case-insensitive).
pub const TEMPLATE_PREFIX: &str = "template";

/// The state of one template page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplatePage {
    /// The page is available and contains this source text.
    Ready(String),
    /// The page exists but cannot currently be read.
    Unreadable {
        /// Human-readable reason shown in diagnostics.
        reason: String,
    },
}

/// A source of named template pages.
///
/// Names passed to [`TemplateSource::page`] are already normalized by
/// [`page_key`] (trimmed, prefix stripped, lowercased).
pub trait TemplateSource: fmt::Debug + Send + Sync {
    /// Looks up one normalized page name.
    fn page(&self, name: &str) -> Option<TemplatePage>;
}

/// Shared reference to a template page source.
pub type TemplatePages = Arc<dyn TemplateSource>;

/// Normalizes a template page name:
/// trim, strip one `template:` prefix (ASCII case-insensitive), trim, and
/// lowercase. Empty names and a bare `template:` are rejected.
pub fn page_key(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let page = match trimmed.split_once(':') {
        Some((prefix, rest)) if prefix.trim().eq_ignore_ascii_case(TEMPLATE_PREFIX) => rest.trim(),
        _ => trimmed,
    };
    if page.is_empty() {
        return None;
    }
    Some(page.to_lowercase())
}

#[derive(Debug, Default)]
struct Pages(HashMap<String, TemplatePage>);

impl TemplateSource for Pages {
    fn page(&self, name: &str) -> Option<TemplatePage> {
        self.0.get(name).cloned()
    }
}

/// An in-memory template source useful for host overrides and tests.
#[derive(Debug, Default)]
pub struct MemoryTemplates {
    pages: HashMap<String, TemplatePage>,
}

impl MemoryTemplates {
    /// Creates an empty page map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or replaces a page. The name is normalized with [`page_key`].
    pub fn insert(
        &mut self,
        name: impl AsRef<str>,
        source: impl Into<String>,
    ) -> Option<TemplatePage> {
        let key = page_key(name.as_ref())?;
        self.pages.insert(key, TemplatePage::Ready(source.into()))
    }

    /// Adds or replaces a page that exists but cannot be read.
    pub fn insert_unreadable(
        &mut self,
        name: impl AsRef<str>,
        reason: impl Into<String>,
    ) -> Option<TemplatePage> {
        let key = page_key(name.as_ref())?;
        self.pages.insert(
            key,
            TemplatePage::Unreadable {
                reason: reason.into(),
            },
        )
    }

    /// Converts the map into a shared [`TemplatePages`] source.
    pub fn into_pages(self) -> TemplatePages {
        Arc::new(self)
    }
}

impl TemplateSource for MemoryTemplates {
    fn page(&self, name: &str) -> Option<TemplatePage> {
        self.pages.get(name).cloned()
    }
}

#[derive(Debug)]
struct Layered {
    primary: TemplatePages,
    fallback: TemplatePages,
}

impl TemplateSource for Layered {
    fn page(&self, name: &str) -> Option<TemplatePage> {
        self.primary.page(name).or_else(|| self.fallback.page(name))
    }
}

/// Layers `primary` in front of `fallback`; lookup stops at the first hit.
pub fn layer(primary: TemplatePages, fallback: TemplatePages) -> TemplatePages {
    Arc::new(Layered { primary, fallback })
}

/// Compile-time embedded standard template directory.
static STDLIB: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/stdlib");

/// Returns the embedded standard template pages.
pub fn stdlib_pages() -> TemplatePages {
    static PAGES: OnceLock<TemplatePages> = OnceLock::new();
    Arc::clone(PAGES.get_or_init(|| Arc::new(embedded_pages())))
}

fn embedded_pages() -> Pages {
    let mut files: Vec<_> = STDLIB.files().collect();
    files.sort_by_key(|file| file.path());
    let mut pages = Pages::default();
    for file in files {
        if !file
            .path()
            .extension()
            .is_some_and(|extension| extension == "orionml")
        {
            continue;
        }
        let Some(stem) = file
            .path()
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        let Some(text) = file.contents_utf8() else {
            continue;
        };
        pages
            .0
            .insert(stem.to_lowercase(), TemplatePage::Ready(text.to_string()));
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_keys_normalize_prefix_case_and_whitespace() {
        assert_eq!(page_key("  template:Small  ").as_deref(), Some("small"));
        assert_eq!(page_key("TEMPLATE:  Note ").as_deref(), Some("note"));
        assert_eq!(page_key("帮助:入门").as_deref(), Some("帮助:入门"));
        assert_eq!(page_key(""), None);
        assert_eq!(page_key("template:"), None);
    }

    #[test]
    fn embedded_stdlib_contains_standard_templates() {
        let pages = stdlib_pages();
        for name in [
            "callout",
            "note",
            "tip",
            "warning",
            "danger",
            "error",
            "aside",
            "banner",
            "hatnote",
            "quote",
            "title",
            "small",
            "signature",
            "indent",
            "fold",
            "flatlist",
            "columns",
            "fields",
            "tabs",
            "theme",
            "navbox",
        ] {
            let page = pages.page(name).unwrap_or_else(|| panic!("missing {name}"));
            assert!(matches!(page, TemplatePage::Ready(_)), "{name}");
        }
        assert!(pages.page("missing").is_none());
    }
}
