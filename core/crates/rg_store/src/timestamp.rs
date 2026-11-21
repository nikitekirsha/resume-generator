//! Timestamps in file names. Always UTC, so names do not depend on the machine's time zone.

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;

const SNAPSHOT_FORMAT: &str = "%Y%m%dT%H%M%SZ";
const BACKUP_FORMAT: &str = "%Y-%m-%d %H%M";

/// `20261121T143600Z`, the prefix of a snapshot file name.
pub(crate) fn snapshot_stamp(time: Timestamp) -> String {
    TimeZone::UTC
        .to_datetime(time)
        .strftime(SNAPSHOT_FORMAT)
        .to_string()
}

/// The inverse of [`snapshot_stamp`].
pub(crate) fn parse_snapshot_stamp(text: &str) -> Option<Timestamp> {
    let civil = DateTime::strptime(SNAPSHOT_FORMAT, text).ok()?;
    TimeZone::UTC.to_timestamp(civil).ok()
}

/// `2026-11-21 1436`, the date part of a backup file name.
pub(crate) fn backup_stamp(time: Timestamp) -> String {
    TimeZone::UTC
        .to_datetime(time)
        .strftime(BACKUP_FORMAT)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_are_utc_and_snapshot_stamps_parse_back() {
        let time: Timestamp = "2026-11-21T14:36:05Z".parse().unwrap();
        assert_eq!(snapshot_stamp(time), "20261121T143605Z");
        assert_eq!(parse_snapshot_stamp("20261121T143605Z"), Some(time));
        assert_eq!(backup_stamp(time), "2026-11-21 1436");
        assert_eq!(parse_snapshot_stamp("nonsense"), None);
    }
}
