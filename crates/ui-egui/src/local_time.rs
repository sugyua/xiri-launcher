//! Dates as the calendar on this computer reads them. GitHub's timestamps are UTC, so a release
//! published late on the 7th in UTC is the 8th in Tokyo: every date the launcher shows goes through
//! [`civil`], which adds the system time zone's offset at that instant (summer time included).
//!
//! Invariants: nothing here panics; when the system zone can't be read, dates fall back to UTC.
//! The desktop looks the zone up at most once every [`RECHECK`], whether that worked or not (a
//! date is drawn many times a frame), so a laptop that travels keeps up; the web build asks the
//! browser.

use xiri_launcher_core::time;

/// `(year, month, day)` of the Unix time `secs` in the system's time zone.
pub(crate) fn civil(secs: i64) -> (i64, u32, u32) {
    civil_at(secs, offset(secs))
}

/// `(year, month, day)` of `secs` seen from `offset` seconds east of UTC.
fn civil_at(secs: i64, offset: i64) -> (i64, u32, u32) {
    time::civil_from_unix(secs.saturating_add(offset))
}

/// How long a looked-up system zone (or the failure to find one) is trusted.
#[cfg(not(target_arch = "wasm32"))]
const RECHECK: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// Seconds east of UTC in the system's time zone at `secs`; 0 when the zone can't be read.
#[cfg(not(target_arch = "wasm32"))]
fn offset(secs: i64) -> i64 {
    let Some(zone) = system_zone() else { return 0 };
    jiff::Timestamp::from_second(secs).map_or(0, |at| i64::from(zone.to_offset(at).seconds()))
}

/// The system zone, looked up again once [`RECHECK`] has passed. jiff caches only a zone it found,
/// so without this an unreadable one (a bad `TZ`, a bare container) would be searched for on
/// every date of every frame.
#[cfg(not(target_arch = "wasm32"))]
fn system_zone() -> Option<jiff::tz::TimeZone> {
    use std::sync::{Mutex, PoisonError};
    use std::time::Instant;
    type Cached = Option<(Instant, Option<jiff::tz::TimeZone>)>;
    static CACHE: Mutex<Cached> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((at, zone)) = cache.as_ref()
        && at.elapsed() < RECHECK
    {
        return zone.clone();
    }
    let zone = jiff::tz::TimeZone::try_system().map_err(|e| log::debug!("couldn't read the system time zone, showing dates in UTC: {e}")).ok();
    *cache = Some((Instant::now(), zone.clone()));
    zone
}

/// Seconds east of UTC in the browser's time zone at `secs`; 0 when it gives nothing sensible.
#[cfg(target_arch = "wasm32")]
fn offset(secs: i64) -> i64 {
    let at = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(secs as f64 * 1000.0));
    offset_from_west_minutes(at.get_timezone_offset())
}

/// `Date.getTimezoneOffset()` (minutes *west* of UTC) as seconds east of UTC; 0 when the
/// browser gives nothing sensible. Real zones are within a day of UTC.
#[cfg(any(target_arch = "wasm32", test))]
fn offset_from_west_minutes(west: f64) -> i64 {
    if west.is_finite() && west.abs() <= 24.0 * 60.0 { -(west.round() as i64) * 60 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::{civil, civil_at, offset_from_west_minutes};

    #[test]
    fn a_date_follows_the_zone_it_is_read_in() {
        // 2026-10-07 22:30 UTC.
        let at = 1_791_412_200;
        assert_eq!(civil_at(at, 0), (2026, 10, 7));
        // Tokyo, UTC+9: already the 8th.
        assert_eq!(civil_at(at, 9 * 3600), (2026, 10, 8));
        // New York in summer, UTC−4: still the 7th.
        assert_eq!(civil_at(at, -4 * 3600), (2026, 10, 7));
        // Just after midnight UTC on the 8th, Los Angeles (UTC−7) reads the 7th.
        assert_eq!(civil_at(1_791_417_660, -7 * 3600), (2026, 10, 7));
        // Out-of-range offsets saturate rather than overflow.
        assert_eq!(civil_at(i64::MAX, 3600), civil_at(i64::MAX, 0));
    }

    #[test]
    fn offsets_cross_month_year_and_leap_day_boundaries() {
        // 2026-12-31 23:30 UTC: UTC+1 already reads the next year.
        assert_eq!(civil_at(1_798_759_800, 0), (2026, 12, 31));
        assert_eq!(civil_at(1_798_759_800, 3600), (2027, 1, 1));
        // 2028-02-29 00:30 UTC: UTC-1 still reads the 28th of the leap February.
        assert_eq!(civil_at(1_835_397_000, 0), (2028, 2, 29));
        assert_eq!(civil_at(1_835_397_000, -3600), (2028, 2, 28));
        // Before the epoch, and a half-hour zone (UTC+5:30) crossing midnight.
        assert_eq!(civil_at(-1, 0), (1969, 12, 31));
        assert_eq!(civil_at(1_791_412_200, 5 * 3600 + 1800), (2026, 10, 8));
        // A negative offset saturates at the other end too.
        assert_eq!(civil_at(i64::MIN, -3600), civil_at(i64::MIN, 0));
    }

    #[test]
    fn the_browsers_west_minutes_become_seconds_east() {
        assert_eq!(offset_from_west_minutes(0.0), 0);
        // Tokyo is UTC+9, so Date reports -540 minutes west.
        assert_eq!(offset_from_west_minutes(-540.0), 9 * 3600);
        // New York in winter is UTC-5; India is UTC+5:30.
        assert_eq!(offset_from_west_minutes(300.0), -5 * 3600);
        assert_eq!(offset_from_west_minutes(-330.0), 5 * 3600 + 1800);
        // A fractional report rounds to the nearest minute.
        assert_eq!(offset_from_west_minutes(59.6), -3600);
        // A full day either way is the limit; beyond it, and for non-numbers, UTC.
        assert_eq!(offset_from_west_minutes(24.0 * 60.0), -24 * 3600);
        assert_eq!(offset_from_west_minutes(-24.0 * 60.0), 24 * 3600);
        assert_eq!(offset_from_west_minutes(24.0 * 60.0 + 1.0), 0);
        assert_eq!(offset_from_west_minutes(f64::NAN), 0);
        assert_eq!(offset_from_west_minutes(f64::INFINITY), 0);
    }

    #[test]
    fn midnight_exactly_belongs_to_the_new_day() {
        // Nepal is UTC+5:45: 2026-10-07 18:15 UTC is exactly midnight on the 8th there,
        // and one second earlier is still the 7th.
        assert_eq!(civil_at(1_791_396_899, 5 * 3600 + 45 * 60), (2026, 10, 7));
        assert_eq!(civil_at(1_791_396_900, 5 * 3600 + 45 * 60), (2026, 10, 8));
        // São Paulo is UTC-3: 2026-10-08 03:00 UTC is exactly midnight on the 8th,
        // and one second earlier is still the 7th.
        assert_eq!(civil_at(1_791_428_399, -3 * 3600), (2026, 10, 7));
        assert_eq!(civil_at(1_791_428_400, -3 * 3600), (2026, 10, 8));
        // A 30-day month and a non-leap February end where the calendar says:
        // 2026-04-30 23:30 UTC at UTC+1 is 1 May; 2027-02-28 23:30 UTC at UTC+1 is 1 March.
        assert_eq!(civil_at(1_777_591_800, 3600), (2026, 5, 1));
        assert_eq!(civil_at(1_803_857_400, 3600), (2027, 3, 1));
    }

    #[test]
    fn the_browsers_offset_rounds_halves_away_from_zero_and_checks_before_rounding() {
        // Exactly half a minute rounds away from zero, in both directions.
        assert_eq!(offset_from_west_minutes(59.5), -3600);
        assert_eq!(offset_from_west_minutes(-59.5), 3600);
        // Just under half a minute stays with the minute below; under half a minute
        // from UTC is UTC.
        assert_eq!(offset_from_west_minutes(59.49), -59 * 60);
        assert_eq!(offset_from_west_minutes(0.49), 0);
        assert_eq!(offset_from_west_minutes(-0.49), 0);
        // Nepal's UTC+5:45 is -345 minutes west.
        assert_eq!(offset_from_west_minutes(-345.0), 5 * 3600 + 45 * 60);
        // The day limit is checked on the report itself, before rounding: 1439.6 is
        // accepted and rounds up to a full day, while 1440.4 is refused as nonsense
        // even though it would round back to the limit.
        assert_eq!(offset_from_west_minutes(1439.6), -24 * 3600);
        assert_eq!(offset_from_west_minutes(-1439.6), 24 * 3600);
        assert_eq!(offset_from_west_minutes(1440.4), 0);
        assert_eq!(offset_from_west_minutes(-1440.4), 0);
        assert_eq!(offset_from_west_minutes(f64::NEG_INFINITY), 0);
    }

    #[test]
    fn civil_falls_back_to_utc_at_the_extremes_it_cannot_place() {
        // No system zone or browser can place i64::MIN/MAX, so the offset lookup gives
        // up (0) and the date is the UTC one — never a panic, whatever the zone is.
        assert_eq!(civil(i64::MAX), civil_at(i64::MAX, 0));
        assert_eq!(civil(i64::MIN), civil_at(i64::MIN, 0));
    }
}
