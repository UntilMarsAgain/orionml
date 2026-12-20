use super::*;

use chrono::TimeZone;

fn fixed() -> EnvSnapshot {
    let utc = Utc
        .with_ymd_and_hms(2026, 12, 21, 12, 34, 56)
        .single()
        .unwrap();
    EnvSnapshot::fixed(utc, 8 * 3600, "Asia/Shanghai", BuildMode::Full)
}

#[test]
fn exposes_complete_environment_with_utc_and_local_times() {
    let vars: std::collections::HashMap<String, String> = fixed().variables().into_iter().collect();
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
