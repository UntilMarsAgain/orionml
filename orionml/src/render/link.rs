//! Internal link resolution interface.
//!
//! The parser/expander only records the raw target of `[[target|display]]`
//! links; resolution happens when the tree is rendered, through a
//! host-provided [`LinkResolver`]. Returning `None` (or providing no resolver
//! at all) renders the missing/red-link form.

/// A host-provided resolver for internal wiki links.
pub trait LinkResolver {
    /// Resolves a raw wiki-link target (the text before `|`, not trimmed or
    /// unescaped). Returning `None` means the target does not exist.
    fn resolve(&self, target: &str) -> Option<ResolvedLink>;
}

/// The result of resolving an internal wiki link.
pub enum ResolvedLink {
    /// A resolved link: its destination plus extra attributes for the `<a>`.
    Link {
        /// The link destination; it is normalized like ordinary link URLs.
        url: String,
        /// Extra attributes to write on the `<a>`. A `class` attribute is
        /// merged into the element's class list instead of duplicated.
        attributes: Vec<(String, String)>,
    },
    /// A complete host-provided element. The closure receives the rendered
    /// display text (HTML-escaped) and returns the full element HTML; the
    /// renderer adds nothing around it.
    Node(Box<dyn Fn(&str) -> String + Send + Sync>),
}

impl ResolvedLink {
    /// Creates a resolved link with no extra attributes.
    pub fn link(url: impl Into<String>) -> Self {
        Self::Link {
            url: url.into(),
            attributes: Vec::new(),
        }
    }

    /// Adds an attribute to a resolved link (ignored for other variants).
    pub fn attribute(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        if let Self::Link { attributes, .. } = &mut self {
            attributes.push((key.into(), value.into()));
        }
        self
    }
}
