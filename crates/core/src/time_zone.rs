//! A time zone, as the contract's `timeZone` options name it: an IANA name (`Europe/Oslo`), the
//! system's own, or a fixed offset from UTC.
//!
//! Names are read from the IANA database through `jiff`: the system's own copy where it has one
//! (`/usr/share/zoneinfo` on macOS and Linux), a bundled copy where it has none (Windows). A part
//! asks a zone one thing: how far its clock is ahead of UTC at a moment, which moves when the zone
//! changes its clock.

use jiff::Timestamp;
use jiff::tz::{self, Offset};

/// A time zone: its clock's offset from UTC at any moment.
#[derive(Debug, Clone)]
pub struct TimeZone(tz::TimeZone);

impl TimeZone {
    /// The system's own zone (`TZ`, else the system's setting), UTC where it cannot be read.
    pub fn system() -> TimeZone {
        TimeZone(tz::TimeZone::try_system().unwrap_or(tz::TimeZone::UTC))
    }

    /// UTC.
    pub fn utc() -> TimeZone {
        TimeZone(tz::TimeZone::UTC)
    }

    /// The zone an IANA name names (`Europe/Oslo`, `America/New_York`, `UTC`); none for a name
    /// the database does not know.
    pub fn named(name: &str) -> Option<TimeZone> {
        tz::TimeZone::get(name).ok().map(TimeZone)
    }

    /// A clock `minutes` east of UTC that never changes.
    pub fn fixed(minutes: i32) -> TimeZone {
        Offset::from_seconds(minutes.saturating_mul(60))
            .map_or_else(|_| TimeZone::utc(), |o| TimeZone(tz::TimeZone::fixed(o)))
    }

    /// The zone's IANA name, where it has one.
    pub fn name(&self) -> Option<&str> {
        self.0.iana_name()
    }

    /// How far the zone's clock is ahead of UTC at `at` (ms since the epoch), in ms.
    pub fn offset_ms(&self, at: i64) -> i64 {
        Timestamp::from_millisecond(at).map_or(0, |ts| self.0.to_offset(ts).seconds() as i64 * 1000)
    }

    /// `at` (ms since the epoch) on the zone's clock: ms since the epoch as if the clock were UTC.
    pub fn local_ms(&self, at: i64) -> i64 {
        at + self.offset_ms(at)
    }
}

impl Default for TimeZone {
    /// The system's own, as a part's `timeZone` left out is.
    fn default() -> TimeZone {
        TimeZone::system()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3_600_000;

    #[test]
    fn a_named_zone_follows_its_clock_changes() {
        let oslo = TimeZone::named("Europe/Oslo").expect("the database knows Oslo");
        assert_eq!(oslo.name(), Some("Europe/Oslo"));
        // 2026-01-15 and 2026-07-15 at noon UTC: winter is an hour ahead, summer two.
        assert_eq!(oslo.offset_ms(1_768_478_400_000), HOUR);
        assert_eq!(oslo.offset_ms(1_784_116_800_000), 2 * HOUR);
        assert!(TimeZone::named("Nowhere/Tidevann").is_none());
    }

    #[test]
    fn a_fixed_zone_never_changes() {
        let z = TimeZone::fixed(-150);
        assert_eq!(z.offset_ms(0), -150 * 60_000);
        assert_eq!(z.local_ms(1_784_116_800_000), 1_784_116_800_000 - 150 * 60_000);
        assert_eq!(TimeZone::utc().offset_ms(1_784_116_800_000), 0);
    }
}
