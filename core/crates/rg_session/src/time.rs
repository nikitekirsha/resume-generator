//! Time helpers: the shared clock and millisecond arithmetic on timestamps.

use std::sync::Arc;

use jiff::{Timestamp, tz::TimeZone};
use rg_model::PartialDate;
use rg_store::Clock;

/// One clock shared by the store and the session layer.
#[derive(Clone)]
pub(crate) struct SharedClock(pub(crate) Arc<dyn Clock>);

impl Clock for SharedClock {
    fn now(&self) -> Timestamp {
        self.0.now()
    }
}

/// Milliseconds from `earlier` to `later`; negative when the clock went backwards.
pub(crate) fn millis_between(earlier: Timestamp, later: Timestamp) -> i64 {
    let millis = later.duration_since(earlier).as_millis();
    i64::try_from(millis).unwrap_or(if millis < 0 { i64::MIN } else { i64::MAX })
}

/// `time` moved forward by `millis`.
#[cfg(test)]
pub(crate) fn plus_millis(time: Timestamp, millis: i64) -> Timestamp {
    time.checked_add(jiff::SignedDuration::from_millis(millis))
        .unwrap_or(time)
}

/// The calendar date of `now` (UTC) as the checks and the date parser take it.
pub(crate) fn today(now: Timestamp) -> PartialDate {
    let date = now.to_zoned_datetime(TimeZone::UTC).date();
    PartialDate {
        year: u16::try_from(date.year()).unwrap_or(2000),
        month: u8::try_from(date.month()).ok(),
    }
}

/// `yyyy-mm-dd` of `now` (UTC), for file names.
pub(crate) fn iso_date(now: Timestamp) -> String {
    let date = now.to_zoned_datetime(TimeZone::UTC).date();
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

/// `20261121T143600Z` of `now` (UTC), for names of files set aside.
pub(crate) fn file_stamp(now: Timestamp) -> String {
    TimeZone::UTC
        .to_datetime(now)
        .strftime("%Y%m%dT%H%M%SZ")
        .to_string()
}
