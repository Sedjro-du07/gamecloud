//! The association's clock.
//!
//! Instants are stored in UTC. Organisers type, and members read, the
//! time in Benin: UTC+1 all year, with no daylight saving. Every date a
//! person types or reads goes through here, so that "20:00" on a form is
//! 20:00 on the wall.

use chrono::{DateTime, FixedOffset, NaiveDateTime, Offset, TimeDelta, TimeZone, Utc};

/// Seconds between UTC and Benin time.
const OFFSET_SECONDS: i32 = 3600;

/// `at`, on the association's clock.
#[must_use]
pub fn local(at: DateTime<Utc>) -> DateTime<FixedOffset> {
    at.with_timezone(&FixedOffset::east_opt(OFFSET_SECONDS).unwrap_or_else(|| Utc.fix()))
}

/// The instant at which the association's clock reads `wall`.
#[must_use]
pub fn from_local(wall: NaiveDateTime) -> DateTime<Utc> {
    Utc.from_utc_datetime(&(wall - TimeDelta::seconds(i64::from(OFFSET_SECONDS))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(raw: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M").unwrap()
    }

    #[test]
    fn eight_in_the_evening_in_benin_is_seven_utc() {
        assert_eq!(from_local(wall("2026-12-18T20:00")).to_rfc3339(), "2026-12-18T19:00:00+00:00");
    }

    #[test]
    fn what_is_typed_is_what_is_read() {
        for raw in ["2026-12-18T20:00", "2026-07-01T00:30", "2026-12-31T23:59"] {
            assert_eq!(local(from_local(wall(raw))).format("%Y-%m-%dT%H:%M").to_string(), raw);
        }
    }

    #[test]
    fn the_day_turns_at_midnight_in_benin() {
        let at = DateTime::parse_from_rfc3339("2026-12-18T23:30:00Z").unwrap().with_timezone(&Utc);
        assert_eq!(local(at).format("%d/%m %H:%M").to_string(), "19/12 00:30");
    }
}
