//! UTC time helpers (docs/17 §4.2: timestamps serialize as ISO-8601 UTC strings).

use chrono::{SecondsFormat, Utc};

/// Returns the current time as an RFC 3339 / ISO-8601 UTC string with millisecond precision.
pub fn current_timestamp_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Returns an RFC 3339 UTC timestamp `days` after the current time (used for backup
/// retention deadlines).
pub fn timestamp_after_days(days: u32) -> String {
    Utc::now()
        .checked_add_signed(chrono::Duration::days(days as i64))
        .unwrap_or_else(Utc::now)
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_is_utc_rfc3339() {
        let ts = current_timestamp_iso();
        assert!(ts.ends_with('Z'));
        let parsed = chrono::DateTime::parse_from_rfc3339(&ts).expect("valid rfc3339");
        assert_eq!(parsed.offset().local_minus_utc(), 0);
    }
}
