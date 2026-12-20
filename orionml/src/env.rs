//! Built-in environment information for templates and browser metadata.
//!
//! This file is the single catalog of built-in variable names and values.
//! Add or remove fields in [`EnvSnapshot::variables`] and update the JSON
//! projection in [`EnvSnapshot::to_js_json`] so templates and the browser can
//! share the same environment description.
//!
//! All built-in fields are always defined. A field with no meaningful value
//! resolves to an empty string, while unknown or unavailable information
//! resolves to `"unknown"`.

use chrono::{DateTime, FixedOffset, Local, Offset, TimeZone, Utc};

include!(concat!(env!("OUT_DIR"), "/compiler_build_info.rs"));

/// Reserved built-in namespace roots. User variables cannot use these names
/// or any dotted name below them.
pub const RESERVED_PREFIXES: [&str; 4] = ["orionml", "build", "platform", "runtime"];

/// Browser runtime values that can be written as `{{runtime.*}}`
/// placeholders in templates. They are rendered as markers and filled by the
/// default JavaScript; they are never resolved at compile time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeField {
    /// Live browser UTC datetime (`runtime.datetime.utc`).
    DateTimeUtc,
    /// Live browser local datetime (`runtime.datetime.local`).
    DateTimeLocal,
    /// Live browser UTC date (`runtime.date.utc`).
    DateUtc,
    /// Live browser local date (`runtime.date.local`).
    DateLocal,
    /// Live browser UTC time (`runtime.time.utc`).
    TimeUtc,
    /// Live browser local time (`runtime.time.local`).
    TimeLocal,
    /// Browser timezone name (`runtime.timezone.name`).
    TimezoneName,
    /// Browser timezone offset (`runtime.timezone.offset`).
    TimezoneOffset,
    /// Browser locale (`runtime.locale`).
    Locale,
    /// Browser platform string (`runtime.platform`).
    Platform,
    /// Browser user agent (`runtime.userAgent`).
    UserAgent,
    /// Script mount mode (`runtime.mode`).
    Mode,
    /// Snapshot at script initialization (`runtime.initialized.datetime.utc`).
    InitializedDateTimeUtc,
    /// Snapshot at script initialization (`runtime.initialized.datetime.local`).
    InitializedDateTimeLocal,
    /// Snapshot at script initialization (`runtime.initialized.date.utc`).
    InitializedDateUtc,
    /// Snapshot at script initialization (`runtime.initialized.date.local`).
    InitializedDateLocal,
    /// Snapshot at script initialization (`runtime.initialized.time.utc`).
    InitializedTimeUtc,
    /// Snapshot at script initialization (`runtime.initialized.time.local`).
    InitializedTimeLocal,
    /// Snapshot timestamp in seconds (`runtime.initialized.timestamp`).
    InitializedTimestamp,
    /// Snapshot timestamp in milliseconds (`runtime.initialized.timestampMs`).
    InitializedTimestampMs,
}

impl RuntimeField {
    /// Parses a placeholder name such as `runtime.datetime.utc`.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "runtime.datetime.utc" => RuntimeField::DateTimeUtc,
            "runtime.datetime.local" => RuntimeField::DateTimeLocal,
            "runtime.date.utc" => RuntimeField::DateUtc,
            "runtime.date.local" => RuntimeField::DateLocal,
            "runtime.time.utc" => RuntimeField::TimeUtc,
            "runtime.time.local" => RuntimeField::TimeLocal,
            "runtime.timezone.name" => RuntimeField::TimezoneName,
            "runtime.timezone.offset" => RuntimeField::TimezoneOffset,
            "runtime.locale" => RuntimeField::Locale,
            "runtime.platform" => RuntimeField::Platform,
            "runtime.userAgent" => RuntimeField::UserAgent,
            "runtime.mode" => RuntimeField::Mode,
            "runtime.initialized.datetime.utc" => RuntimeField::InitializedDateTimeUtc,
            "runtime.initialized.datetime.local" => RuntimeField::InitializedDateTimeLocal,
            "runtime.initialized.date.utc" => RuntimeField::InitializedDateUtc,
            "runtime.initialized.date.local" => RuntimeField::InitializedDateLocal,
            "runtime.initialized.time.utc" => RuntimeField::InitializedTimeUtc,
            "runtime.initialized.time.local" => RuntimeField::InitializedTimeLocal,
            "runtime.initialized.timestamp" => RuntimeField::InitializedTimestamp,
            "runtime.initialized.timestampMs" => RuntimeField::InitializedTimestampMs,
            _ => return None,
        })
    }

    /// Placeholder name without the `{{` / `}}` delimiters.
    pub fn name(self) -> &'static str {
        match self {
            RuntimeField::DateTimeUtc => "runtime.datetime.utc",
            RuntimeField::DateTimeLocal => "runtime.datetime.local",
            RuntimeField::DateUtc => "runtime.date.utc",
            RuntimeField::DateLocal => "runtime.date.local",
            RuntimeField::TimeUtc => "runtime.time.utc",
            RuntimeField::TimeLocal => "runtime.time.local",
            RuntimeField::TimezoneName => "runtime.timezone.name",
            RuntimeField::TimezoneOffset => "runtime.timezone.offset",
            RuntimeField::Locale => "runtime.locale",
            RuntimeField::Platform => "runtime.platform",
            RuntimeField::UserAgent => "runtime.userAgent",
            RuntimeField::Mode => "runtime.mode",
            RuntimeField::InitializedDateTimeUtc => "runtime.initialized.datetime.utc",
            RuntimeField::InitializedDateTimeLocal => "runtime.initialized.datetime.local",
            RuntimeField::InitializedDateUtc => "runtime.initialized.date.utc",
            RuntimeField::InitializedDateLocal => "runtime.initialized.date.local",
            RuntimeField::InitializedTimeUtc => "runtime.initialized.time.utc",
            RuntimeField::InitializedTimeLocal => "runtime.initialized.time.local",
            RuntimeField::InitializedTimestamp => "runtime.initialized.timestamp",
            RuntimeField::InitializedTimestampMs => "runtime.initialized.timestampMs",
        }
    }
}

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

struct TimeStrings {
    datetime_utc: String,
    datetime_local: String,
    date_utc: String,
    date_local: String,
    time_utc: String,
    time_local: String,
    timestamp: String,
    timestamp_ms: String,
    offset: String,
}

impl TimeStrings {
    fn unknown() -> Self {
        let unknown = || "unknown".to_string();
        Self {
            datetime_utc: unknown(),
            datetime_local: unknown(),
            date_utc: unknown(),
            date_local: unknown(),
            time_utc: unknown(),
            time_local: unknown(),
            timestamp: unknown(),
            timestamp_ms: unknown(),
            offset: unknown(),
        }
    }
}

impl EnvSnapshot {
    /// Captures the current time and local timezone for a library build.
    pub fn capture() -> Self {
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

    /// All built-in template variables in catalog order.
    ///
    /// Every entry is always present: missing/empty values become `""` and
    /// unavailable information becomes `"unknown"`.
    pub fn variables(&self) -> Vec<(String, String)> {
        let (major, minor, patch, pre) = version_parts();
        let now = self.time_strings(self.now_utc);
        let compiled = self.compiled_time_strings();
        let timezone_name = if self.local_name.trim().is_empty() {
            "unknown".to_string()
        } else {
            self.local_name.clone()
        };

        let mut vars = Vec::new();
        let mut push = |name: &str, value: String| {
            vars.push((name.to_string(), value));
        };

        push("orionml.name", "OrionML".to_string());
        push("orionml.version", env!("CARGO_PKG_VERSION").to_string());
        push("orionml.version.major", major);
        push("orionml.version.minor", minor);
        push("orionml.version.patch", patch);
        push("orionml.version.pre", pre);
        push("orionml.profile", non_empty_or_unknown(BUILD_PROFILE));
        push(
            "orionml.rust.version",
            non_empty_or_unknown(BUILD_RUST_VERSION),
        );
        push(
            "orionml.rust.channel",
            non_empty_or_unknown(BUILD_RUST_CHANNEL),
        );
        push("orionml.compiled.datetime.utc", compiled.datetime_utc);
        push("orionml.compiled.datetime.local", compiled.datetime_local);
        push("orionml.compiled.date.utc", compiled.date_utc);
        push("orionml.compiled.date.local", compiled.date_local);
        push("orionml.compiled.time.utc", compiled.time_utc);
        push("orionml.compiled.time.local", compiled.time_local);
        push("orionml.compiled.timestamp", compiled.timestamp);
        push("orionml.compiled.timestamp.ms", compiled.timestamp_ms);
        push("orionml.commit", non_empty_or_unknown(BUILD_GIT_COMMIT));
        push(
            "orionml.commit.short",
            non_empty_or_unknown(BUILD_GIT_COMMIT_SHORT),
        );
        push("orionml.dirty", non_empty_or_unknown(BUILD_GIT_DIRTY));

        push("platform.os", std::env::consts::OS.to_string());
        push("platform.family", std::env::consts::FAMILY.to_string());
        push("platform.arch", std::env::consts::ARCH.to_string());
        push("platform.target", non_empty_or_unknown(BUILD_TARGET));
        push("platform.pointer_width", usize::BITS.to_string());
        push(
            "platform.endian",
            if cfg!(target_endian = "little") {
                "little".to_string()
            } else if cfg!(target_endian = "big") {
                "big".to_string()
            } else {
                "unknown".to_string()
            },
        );
        push(
            "platform.exe_suffix",
            std::env::consts::EXE_SUFFIX.to_string(),
        );

        push("build.datetime.utc", now.datetime_utc);
        push("build.datetime.local", now.datetime_local);
        push("build.date.utc", now.date_utc);
        push("build.date.local", now.date_local);
        push("build.time.utc", now.time_utc);
        push("build.time.local", now.time_local);
        push("build.timestamp", now.timestamp);
        push("build.timestamp.ms", now.timestamp_ms);
        push("build.timezone.name", timezone_name);
        push("build.timezone.offset", now.offset);
        push("build.mode", self.mode.as_str().to_string());
        push("build.encoding", "utf-8".to_string());
        vars
    }

    /// Serializes compile-time and document-build metadata for the browser.
    ///
    /// Browser runtime data (current time, locale, user agent) is added by the
    /// default JavaScript after this JSON is loaded.
    pub fn to_js_json(&self) -> String {
        let (major, minor, patch, pre) = version_parts();
        let now = self.time_strings(self.now_utc);
        let compiled = self.compiled_time_strings();
        let timezone_name = if self.local_name.trim().is_empty() {
            "unknown".to_string()
        } else {
            self.local_name.clone()
        };

        format!(
            concat!(
                "{{",
                "\"orionml\":{{",
                "\"name\":{},",
                "\"version\":{},",
                "\"versionParts\":{{\"major\":{},\"minor\":{},\"patch\":{},\"pre\":{}}},",
                "\"profile\":{},",
                "\"rust\":{{\"version\":{},\"channel\":{}}},",
                "\"compiled\":{},",
                "\"commit\":{},",
                "\"commitShort\":{},",
                "\"dirty\":{}",
                "}},",
                "\"build\":{{",
                "\"datetime\":{{\"utc\":{},\"local\":{}}},",
                "\"date\":{{\"utc\":{},\"local\":{}}},",
                "\"time\":{{\"utc\":{},\"local\":{}}},",
                "\"timestamp\":{},",
                "\"timestampMs\":{},",
                "\"timezone\":{{\"name\":{},\"offset\":{}}},",
                "\"mode\":{},",
                "\"encoding\":{}",
                "}},",
                "\"platform\":{{",
                "\"os\":{},",
                "\"family\":{},",
                "\"arch\":{},",
                "\"target\":{},",
                "\"pointerWidth\":{},",
                "\"endian\":{},",
                "\"exeSuffix\":{}",
                "}}",
                "}}"
            ),
            json_string("OrionML"),
            json_string(env!("CARGO_PKG_VERSION")),
            json_string(&major),
            json_string(&minor),
            json_string(&patch),
            json_string(&pre),
            json_string(&non_empty_or_unknown(BUILD_PROFILE)),
            json_string(&non_empty_or_unknown(BUILD_RUST_VERSION)),
            json_string(&non_empty_or_unknown(BUILD_RUST_CHANNEL)),
            time_json(&compiled),
            json_string(&non_empty_or_unknown(BUILD_GIT_COMMIT)),
            json_string(&non_empty_or_unknown(BUILD_GIT_COMMIT_SHORT)),
            json_string(&non_empty_or_unknown(BUILD_GIT_DIRTY)),
            json_string(&now.datetime_utc),
            json_string(&now.datetime_local),
            json_string(&now.date_utc),
            json_string(&now.date_local),
            json_string(&now.time_utc),
            json_string(&now.time_local),
            json_string(&now.timestamp),
            json_string(&now.timestamp_ms),
            json_string(&timezone_name),
            json_string(&now.offset),
            json_string(self.mode.as_str()),
            json_string("utf-8"),
            json_string(std::env::consts::OS),
            json_string(std::env::consts::FAMILY),
            json_string(std::env::consts::ARCH),
            json_string(&non_empty_or_unknown(BUILD_TARGET)),
            json_string(&usize::BITS.to_string()),
            json_string(if cfg!(target_endian = "little") {
                "little"
            } else if cfg!(target_endian = "big") {
                "big"
            } else {
                "unknown"
            }),
            json_string(std::env::consts::EXE_SUFFIX),
        )
    }

    fn time_strings(&self, utc: DateTime<Utc>) -> TimeStrings {
        let local = self.local_datetime(utc);
        let offset = local.offset().fix();
        TimeStrings {
            datetime_utc: utc.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
            datetime_local: local.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
            date_utc: utc.format("%Y-%m-%d").to_string(),
            date_local: local.format("%Y-%m-%d").to_string(),
            time_utc: utc.format("%H:%M:%S").to_string(),
            time_local: local.format("%H:%M:%S").to_string(),
            timestamp: utc.timestamp().to_string(),
            timestamp_ms: utc.timestamp_millis().to_string(),
            offset: format_offset(offset),
        }
    }

    fn compiled_time_strings(&self) -> TimeStrings {
        if BUILD_COMPILED_AT <= 0 {
            return TimeStrings::unknown();
        }
        match Utc.timestamp_opt(BUILD_COMPILED_AT, 0).single() {
            Some(utc) => self.time_strings(utc),
            None => TimeStrings::unknown(),
        }
    }

    fn local_datetime(&self, utc: DateTime<Utc>) -> DateTime<FixedOffset> {
        match self.local_offset {
            Some(offset) => utc.with_timezone(&offset),
            None => {
                let local = utc.with_timezone(&Local);
                let offset = local.offset().fix();
                local.with_timezone(&offset)
            }
        }
    }
}

/// Whether `name` falls in a reserved built-in namespace.
pub fn is_reserved_name(name: &str) -> bool {
    RESERVED_PREFIXES
        .iter()
        .any(|prefix| name == *prefix || name.starts_with(&format!("{prefix}.")))
}

fn version_parts() -> (String, String, String, String) {
    let raw = env!("CARGO_PKG_VERSION");
    let core_and_pre = raw.split('+').next().unwrap_or(raw);
    let (core, pre) = match core_and_pre.split_once('-') {
        Some((core, pre)) => (core, pre.to_string()),
        None => (core_and_pre, String::new()),
    };
    let mut parts = core.split('.');
    let major = parts.next().unwrap_or("unknown").to_string();
    let minor = parts.next().unwrap_or("unknown").to_string();
    let patch = parts.next().unwrap_or("unknown").to_string();
    (major, minor, patch, pre)
}

fn non_empty_or_unknown(value: &str) -> String {
    if value.trim().is_empty() {
        "unknown".to_string()
    } else {
        value.to_string()
    }
}

fn timezone_fallback_name(offset: FixedOffset) -> String {
    let seconds = offset.local_minus_utc();
    if seconds == 0 {
        "UTC".to_string()
    } else {
        format!("UTC{}", format_offset(offset))
    }
}

fn format_offset(offset: FixedOffset) -> String {
    let total = offset.local_minus_utc();
    let sign = if total < 0 { '-' } else { '+' };
    let abs = total.unsigned_abs();
    let hours = abs / 3600;
    let minutes = (abs % 3600) / 60;
    format!("{sign}{hours:02}:{minutes:02}")
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            ch if (ch as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", ch as u32));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn time_json(time: &TimeStrings) -> String {
    format!(
        concat!(
            "{{",
            "\"datetime\":{{\"utc\":{},\"local\":{}}},",
            "\"date\":{{\"utc\":{},\"local\":{}}},",
            "\"time\":{{\"utc\":{},\"local\":{}}},",
            "\"timestamp\":{},",
            "\"timestampMs\":{}",
            "}}"
        ),
        json_string(&time.datetime_utc),
        json_string(&time.datetime_local),
        json_string(&time.date_utc),
        json_string(&time.date_local),
        json_string(&time.time_utc),
        json_string(&time.time_local),
        json_string(&time.timestamp),
        json_string(&time.timestamp_ms),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed() -> EnvSnapshot {
        let utc = Utc
            .with_ymd_and_hms(2026, 12, 21, 12, 34, 56)
            .single()
            .unwrap();
        EnvSnapshot::fixed(utc, 8 * 3600, "Asia/Shanghai", BuildMode::Full)
    }

    #[test]
    fn exposes_complete_environment_with_utc_and_local_times() {
        let vars: std::collections::HashMap<String, String> =
            fixed().variables().into_iter().collect();
        assert_eq!(
            vars.get("orionml.name").map(String::as_str),
            Some("OrionML")
        );
        assert_eq!(
            vars.get("orionml.version").map(String::as_str),
            Some(env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(
            vars.get("build.datetime.utc").map(String::as_str),
            Some("2026-12-21T12:34:56Z")
        );
        assert_eq!(
            vars.get("build.datetime.local").map(String::as_str),
            Some("2026-12-21T20:34:56+08:00")
        );
        assert_eq!(
            vars.get("build.date.utc").map(String::as_str),
            Some("2026-12-21")
        );
        assert_eq!(
            vars.get("build.date.local").map(String::as_str),
            Some("2026-12-21")
        );
        assert_eq!(
            vars.get("build.time.utc").map(String::as_str),
            Some("12:34:56")
        );
        assert_eq!(
            vars.get("build.time.local").map(String::as_str),
            Some("20:34:56")
        );
        assert_eq!(
            vars.get("build.timestamp").map(String::as_str),
            Some("1797856496")
        );
        assert_eq!(
            vars.get("build.timezone.name").map(String::as_str),
            Some("Asia/Shanghai")
        );
        assert_eq!(
            vars.get("build.timezone.offset").map(String::as_str),
            Some("+08:00")
        );
        assert_eq!(vars.get("build.mode").map(String::as_str), Some("full"));
        assert_eq!(
            vars.get("build.encoding").map(String::as_str),
            Some("utf-8")
        );
        assert!(vars.contains_key("platform.os"));
        assert!(vars.contains_key("platform.arch"));
        assert!(vars.contains_key("platform.family"));
        assert!(vars.contains_key("orionml.compiled.datetime.utc"));
        assert!(vars.contains_key("orionml.rust.version"));
        assert!(vars.contains_key("orionml.commit"));
        for (name, value) in &vars {
            assert!(
                !value.is_empty()
                    || matches!(name.as_str(), "orionml.version.pre" | "platform.exe_suffix")
            );
        }
    }

    #[test]
    fn reserved_names_are_blocked_and_json_is_escaped() {
        assert!(is_reserved_name("orionml.version"));
        assert!(is_reserved_name("build.time.utc"));
        assert!(is_reserved_name("platform.os"));
        assert!(is_reserved_name("runtime.datetime.utc"));
        assert!(!is_reserved_name("orion.version"));
        assert_eq!(
            RuntimeField::parse("runtime.datetime.utc"),
            Some(RuntimeField::DateTimeUtc)
        );
        assert_eq!(
            RuntimeField::parse("runtime.initialized.timestampMs"),
            Some(RuntimeField::InitializedTimestampMs)
        );
        assert_eq!(RuntimeField::parse("runtime.missing"), None);
        let json = fixed().to_js_json();
        assert!(json.contains("\"version\":"));
        assert!(json.contains("\"build\":"));
        assert!(json.contains("\"platform\":"));
        assert!(!json.contains("</script"));
    }
}
