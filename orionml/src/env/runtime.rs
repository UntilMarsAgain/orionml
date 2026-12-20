//! Browser runtime placeholder field catalog.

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
