//! UTC timestamps as RFC 3339 with `Z` (D14).

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// Current UTC instant.
pub fn now_utc() -> OffsetDateTime {
    OffsetDateTime::now_utc()
}

/// Format an instant as RFC 3339 (`…Z` for UTC).
pub fn format_rfc3339(dt: OffsetDateTime) -> Result<String, time::error::Format> {
    dt.format(&Rfc3339)
}

/// Parse RFC 3339 into an offset date-time.
pub fn parse_rfc3339(s: &str) -> Result<OffsetDateTime, time::error::Parse> {
    OffsetDateTime::parse(s, &Rfc3339)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Month;

    #[test]
    fn formats_utc_with_z() {
        let dt = OffsetDateTime::from_unix_timestamp(0).expect("epoch");
        let s = format_rfc3339(dt).expect("format");
        assert!(s.ends_with('Z'), "{s}");
        assert_eq!(s, "1970-01-01T00:00:00Z");
    }

    #[test]
    fn round_trip() {
        let dt = OffsetDateTime::new_utc(
            time::Date::from_calendar_date(2026, Month::December, 4).expect("date"),
            time::Time::from_hms(12, 0, 0).expect("time"),
        );
        let s = format_rfc3339(dt).expect("format");
        let back = parse_rfc3339(&s).expect("parse");
        assert_eq!(dt, back);
    }
}
