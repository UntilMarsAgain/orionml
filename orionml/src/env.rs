//! Built-in environment information for templates and browser metadata.
//!
//! The variable catalog lives in `env/catalog.rs`; this file holds the public
//! types and snapshot constructor, while time formatting, JSON projection and
//! browser runtime fields live in child modules.
//!
//! All built-in fields are always defined. A field with no meaningful value
//! resolves to an empty string, while unknown or unavailable information
//! resolves to `"unknown"`.

use chrono::{DateTime, FixedOffset, Utc};
#[cfg(not(target_arch = "wasm32"))]
use chrono::{Local, Offset};

use time::timezone_fallback_name;

include!(concat!(env!("OUT_DIR"), "/compiler_build_info.rs"));

mod catalog;
mod json;
mod runtime;
#[cfg(test)]
mod tests;
mod time;

pub use runtime::RuntimeField;

/// Reserved built-in namespace roots. User variables cannot use these names
/// or any dotted name below them.
pub const RESERVED_PREFIXES: [&str; 4] = ["orionml", "build", "platform", "runtime"];

/// How the current document is being produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildMode {
    /// Complete HTML document (`--full`).
    Full,
    /// HTML fragment (default CLI output).
    Fragment,
    /// Library usage without a CLI document shell.
    Library,
}

impl BuildMode {
    /// Lowercase value exposed as `build.mode`.
    pub fn as_str(self) -> &'static str {
        match self {
            BuildMode::Full => "full",
            BuildMode::Fragment => "fragment",
            BuildMode::Library => "library",
        }
    }
}

/// A snapshot of compile-time and document-build environment information.
#[derive(Clone, Debug)]
pub struct EnvSnapshot {
    now_utc: DateTime<Utc>,
    local_name: String,
    /// `None` means use the system local timezone at each formatted instant.
    local_offset: Option<FixedOffset>,
    mode: BuildMode,
}

impl EnvSnapshot {
    /// Captures the current time and local timezone for a library build.
    pub fn capture() -> Self {
        #[cfg(target_arch = "wasm32")]
        {
            // Browser WASM has no system clock/timezone implementation in
            // `std`. Keep parsing deterministic and panic-free; browser-bound
            // values can be supplied through `runtime.*` placeholders or an
            // explicit `EnvSnapshot::fixed`.
            let compiled = if BUILD_COMPILED_AT > 0 {
                BUILD_COMPILED_AT
            } else {
                0
            };
            let now_utc = DateTime::<Utc>::from_timestamp(compiled, 0)
                .unwrap_or_else(|| DateTime::<Utc>::from_timestamp(0, 0).expect("epoch is valid"));
            return Self {
                now_utc,
                local_name: "UTC".to_string(),
                local_offset: FixedOffset::east_opt(0),
                mode: BuildMode::Library,
            };
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let now_utc = Utc::now();
            let local = now_utc.with_timezone(&Local);
            let offset = local.offset().fix();
            let local_name = iana_time_zone::get_timezone()
                .ok()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| timezone_fallback_name(offset));
            Self {
                now_utc,
                local_name,
                local_offset: None,
                mode: BuildMode::Library,
            }
        }
    }

    /// Returns a copy with the given document build mode.
    pub fn with_build_mode(mut self, mode: BuildMode) -> Self {
        self.mode = mode;
        self
    }

    /// Creates a deterministic snapshot with a fixed UTC instant, fixed
    /// timezone offset in seconds, timezone name and build mode.
    pub fn fixed(
        now_utc: DateTime<Utc>,
        offset_seconds: i32,
        timezone_name: impl Into<String>,
        mode: BuildMode,
    ) -> Self {
        let offset = FixedOffset::east_opt(offset_seconds)
            .unwrap_or_else(|| FixedOffset::east_opt(0).expect("zero offset is valid"));
        let name = timezone_name.into();
        let local_name = if name.trim().is_empty() {
            timezone_fallback_name(offset)
        } else {
            name
        };
        Self {
            now_utc,
            local_name,
            local_offset: Some(offset),
            mode,
        }
    }

    /// The document build mode recorded in this snapshot.
    pub fn build_mode(&self) -> BuildMode {
        self.mode
    }
}

/// Whether `name` falls in a reserved built-in namespace.
pub fn is_reserved_name(name: &str) -> bool {
    RESERVED_PREFIXES
        .iter()
        .any(|prefix| name == *prefix || name.starts_with(&format!("{prefix}.")))
}
