//! External runtime asset locations and version configuration.

use crate::cli::{Cli, ExternalScript};

pub(crate) const DEFAULT_CDN_BASE: &str = "https://cdn.jsdelivr.net/npm";
pub(crate) const DEFAULT_KATEX_VERSION: &str = "0.16.9";
pub(crate) const DEFAULT_MERMAID_VERSION: &str = "10";
pub(crate) const DEFAULT_HIGHLIGHT_VERSION: &str = "11.7.0";
pub(crate) const DEFAULT_LUCIDE_VERSION: &str = "1.96.0";

const LIBRARIES: &[&str] = &["katex", "mermaid", "highlight", "lucide"];

/// Validates `LIB=VERSION` for `--cdn-version`.
pub(crate) fn parse_version_option(input: &str) -> Result<(String, String), String> {
    let Some((library, version)) = input.split_once('=') else {
        return Err(format!(
            "invalid CDN version `{input}`: expected LIB=VERSION"
        ));
    };
    let library = library.trim().to_ascii_lowercase();
    if !LIBRARIES.contains(&library.as_str()) {
        return Err(format!(
            "unknown CDN library `{library}`: expected one of {}",
            LIBRARIES.join(", ")
        ));
    }
    let version = version.trim();
    validate_version(version)?;
    Ok((library, version.to_string()))
}

pub(crate) fn validate_version(version: &str) -> Result<(), String> {
    if version.is_empty() {
        return Err("CDN version cannot be empty".to_string());
    }
    if !version
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | '+'))
    {
        return Err(format!(
            "invalid CDN version `{version}`: only letters, digits, `.`, `-`, `_` and `+` are allowed"
        ));
    }
    Ok(())
}

/// Validates and normalizes a CDN base URL (`--cdn-base`).
pub(crate) fn validate_base(input: &str) -> Result<String, String> {
    let base = input.trim().trim_end_matches('/');
    if !(base.starts_with("https://") || base.starts_with("http://")) {
        return Err(format!(
            "invalid CDN base `{input}`: expected an http:// or https:// URL"
        ));
    }
    if base.chars().any(|ch| {
        ch.is_whitespace() || ch.is_control() || matches!(ch, '"' | '\'' | '<' | '>' | '\\')
    }) {
        return Err(format!(
            "invalid CDN base `{input}`: URL contains disallowed characters"
        ));
    }
    Ok(base.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CdnConfig {
    base: String,
    katex: String,
    mermaid: String,
    highlight: String,
    lucide: String,
}

impl Default for CdnConfig {
    fn default() -> Self {
        Self {
            base: DEFAULT_CDN_BASE.to_string(),
            katex: DEFAULT_KATEX_VERSION.to_string(),
            mermaid: DEFAULT_MERMAID_VERSION.to_string(),
            highlight: DEFAULT_HIGHLIGHT_VERSION.to_string(),
            lucide: DEFAULT_LUCIDE_VERSION.to_string(),
        }
    }
}

impl CdnConfig {
    pub(crate) fn with_base(mut self, base: &str) -> Result<Self, String> {
        self.base = validate_base(base)?;
        Ok(self)
    }

    pub(crate) fn with_version(mut self, library: &str, version: &str) -> Result<Self, String> {
        let library = library.to_ascii_lowercase();
        if !LIBRARIES.contains(&library.as_str()) {
            return Err(format!("unknown CDN library `{library}`"));
        }
        validate_version(version)?;
        match library.as_str() {
            "katex" => self.katex = version.to_string(),
            "mermaid" => self.mermaid = version.to_string(),
            "highlight" => self.highlight = version.to_string(),
            "lucide" => self.lucide = version.to_string(),
            _ => unreachable!("validated above"),
        }
        Ok(self)
    }

    #[cfg(test)]
    pub(crate) fn base(&self) -> &str {
        &self.base
    }

    #[cfg(test)]
    pub(crate) fn version(&self, library: &str) -> Option<&str> {
        match library {
            "katex" => Some(&self.katex),
            "mermaid" => Some(&self.mermaid),
            "highlight" => Some(&self.highlight),
            "lucide" => Some(&self.lucide),
            _ => None,
        }
    }

    fn url(&self, package: &str, version: &str, path: &str) -> String {
        format!("{}/{package}@{version}/{path}", self.base)
    }

    pub(crate) fn katex_css(&self) -> String {
        self.url("katex", &self.katex, "dist/katex.min.css")
    }

    pub(crate) fn katex_js(&self) -> String {
        self.url("katex", &self.katex, "dist/katex.min.js")
    }

    pub(crate) fn mermaid_js(&self) -> String {
        self.url("mermaid", &self.mermaid, "dist/mermaid.min.js")
    }

    pub(crate) fn highlight_js(&self) -> String {
        self.url(
            "@highlightjs/cdn-assets",
            &self.highlight,
            "highlight.min.js",
        )
    }

    pub(crate) fn highlight_light_css(&self) -> String {
        self.url(
            "@highlightjs/cdn-assets",
            &self.highlight,
            "styles/github.min.css",
        )
    }

    pub(crate) fn highlight_dark_css(&self) -> String {
        self.url(
            "@highlightjs/cdn-assets",
            &self.highlight,
            "styles/github-dark.min.css",
        )
    }

    pub(crate) fn lucide_js(&self) -> String {
        self.url("lucide", &self.lucide, "dist/umd/lucide.min.js")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExternalConfig {
    pub(crate) mode: ExternalScript,
    pub(crate) cdn: CdnConfig,
}

impl ExternalConfig {
    pub(crate) fn from_cli(cli: &Cli) -> Result<Self, String> {
        let mut cdn = CdnConfig::default();
        if let Some(base) = cli.cdn_base.as_deref() {
            cdn = cdn.with_base(base)?;
        }
        let mut seen = std::collections::HashSet::new();
        for (library, version) in &cli.cdn_versions {
            if !seen.insert(library.as_str()) {
                return Err(format!(
                    "CDN version for `{library}` was specified more than once"
                ));
            }
            cdn = cdn.with_version(library, version)?;
        }
        Ok(Self {
            mode: cli.external_script,
            cdn,
        })
    }

    #[cfg(test)]
    pub(crate) fn cdn() -> Self {
        Self {
            mode: ExternalScript::Cdn,
            cdn: CdnConfig::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn none() -> Self {
        Self {
            mode: ExternalScript::None,
            cdn: CdnConfig::default(),
        }
    }
}
