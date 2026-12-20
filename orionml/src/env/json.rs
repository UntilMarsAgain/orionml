//! JSON projection of environment metadata for the browser.

use super::catalog::{non_empty_or_unknown, version_parts};
use super::time::TimeStrings;
use super::*;

impl EnvSnapshot {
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
