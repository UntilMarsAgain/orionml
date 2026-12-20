//! Built-in template variable catalog. Edit this file to add or remove fields.

use super::*;

impl EnvSnapshot {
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
}

pub(super) fn version_parts() -> (String, String, String, String) {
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

pub(super) fn non_empty_or_unknown(value: &str) -> String {
    if value.trim().is_empty() {
        "unknown".to_string()
    } else {
        value.to_string()
    }
}
