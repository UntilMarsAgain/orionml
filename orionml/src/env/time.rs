//! Time formatting for environment snapshots.

use chrono::{DateTime, FixedOffset, Local, Offset, TimeZone, Utc};

use super::{BUILD_COMPILED_AT, EnvSnapshot};

pub(super) struct TimeStrings {
    pub(super) datetime_utc: String,
    pub(super) datetime_local: String,
    pub(super) date_utc: String,
    pub(super) date_local: String,
    pub(super) time_utc: String,
    pub(super) time_local: String,
    pub(super) timestamp: String,
    pub(super) timestamp_ms: String,
    pub(super) offset: String,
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
    pub(super) fn time_strings(&self, utc: DateTime<Utc>) -> TimeStrings {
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

    pub(super) fn compiled_time_strings(&self) -> TimeStrings {
        if BUILD_COMPILED_AT <= 0 {
            return TimeStrings::unknown();
        }
        match Utc.timestamp_opt(BUILD_COMPILED_AT, 0).single() {
            Some(utc) => self.time_strings(utc),
            None => TimeStrings::unknown(),
        }
    }

    pub(super) fn local_datetime(&self, utc: DateTime<Utc>) -> DateTime<FixedOffset> {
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

pub(super) fn timezone_fallback_name(offset: FixedOffset) -> String {
    let seconds = offset.local_minus_utc();
    if seconds == 0 {
        "UTC".to_string()
    } else {
        format!("UTC{}", format_offset(offset))
    }
}

pub(super) fn format_offset(offset: FixedOffset) -> String {
    let total = offset.local_minus_utc();
    let sign = if total < 0 { '-' } else { '+' };
    let abs = total.unsigned_abs();
    let hours = abs / 3600;
    let minutes = (abs % 3600) / 60;
    format!("{sign}{hours:02}:{minutes:02}")
}
