//! What the settings say about the data folder, backups and update checks, in the interface
//! language.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use rg_i18n::{tr, trf, trn};
use rg_store::{BackupRestore, StoreStats};

use crate::dates::short_month_name;

/// What the data folder holds, then what it is: "5 resumes · 7 versions · 2.1 MB · 30 history
/// snapshots. Plain JSON files plus photos, readable without this app."
pub fn storage_summary(stats: &StoreStats) -> String {
    let count = |n: usize| n as u64;
    let numbers = [
        trn(
            count(stats.resumes),
            "{count} resume",
            "{count} resumes",
            &[],
        ),
        trn(
            count(stats.versions),
            "{count} version",
            "{count} versions",
            &[],
        ),
        byte_size(stats.bytes),
        trn(
            count(stats.snapshots),
            "{count} history snapshot",
            "{count} history snapshots",
            &[],
        ),
    ]
    .join(" · ");
    trf(
        "{numbers}. Plain JSON files plus photos, readable without this app.",
        &[("numbers", &numbers)],
    )
}

/// A size in bytes with the largest unit that keeps the number at 1 or more, in powers of
/// 1000: "512 B", "2.1 MB"; one decimal below 10, none from 10.
pub fn byte_size(bytes: u64) -> String {
    let units = [tr("B"), tr("KB"), tr("MB"), tr("GB"), tr("TB")];
    #[expect(clippy::cast_precision_loss, reason = "a size shown to one decimal")]
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < units.len() {
        value /= 1000.0;
        unit += 1;
    }
    let number = if unit == 0 || value >= 10.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    };
    format!("{number} {}", units[unit])
}

/// When the last backup was taken, as the badge says it: "today, 19:36", "yesterday, 19:36",
/// "Mar 4, 19:36".
pub fn last_backup_when(taken: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let (day, time, today) = local(taken, now, zone);
    match days_apart(day, today) {
        0 => trf("today, {time}", &[("time", &time)]),
        1 => trf("yesterday, {time}", &[("time", &time)]),
        _ => trf(
            "{date}, {time}",
            &[("date", &month_day(day)), ("time", &time)],
        ),
    }
}

/// When the last update check ran, as a sentence goes on: "today at 19:36", "yesterday at
/// 19:36", "on Mar 4 at 19:36".
pub fn checked_when(checked: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let (day, time, today) = local(checked, now, zone);
    match days_apart(day, today) {
        0 => trf("today at {time}", &[("time", &time)]),
        1 => trf("yesterday at {time}", &[("time", &time)]),
        _ => trf(
            "on {date} at {time}",
            &[("date", &month_day(day)), ("time", &time)],
        ),
    }
}

/// What a restore from a backup did: "Restored: 2 resumes added, 1 resume replaced (their
/// earlier state is in the history)." and the files it could not read.
pub fn restore_summary(restore: &BackupRestore) -> String {
    let count = |n: usize| n as u64;
    let mut parts = Vec::new();
    if !restore.added.is_empty() {
        parts.push(trn(
            count(restore.added.len()),
            "{count} resume added",
            "{count} resumes added",
            &[],
        ));
    }
    if !restore.replaced.is_empty() {
        parts.push(trn(
            count(restore.replaced.len()),
            "{count} resume replaced (its earlier state is in the history)",
            "{count} resumes replaced (their earlier state is in the history)",
            &[],
        ));
    }
    let summary = if parts.is_empty() {
        tr("The backup holds nothing new.").into_owned()
    } else {
        trf("Restored: {parts}.", &[("parts", &parts.join(", "))])
    };
    if restore.unreadable.is_empty() {
        return summary;
    }
    let skipped = trn(
        count(restore.unreadable.len()),
        "{count} file could not be read.",
        "{count} files could not be read.",
        &[],
    );
    format!("{summary} {skipped}")
}

/// The day and the time of `at` in `zone`, and today's date there.
fn local(at: Timestamp, now: Timestamp, zone: &TimeZone) -> (Date, String, Date) {
    let local = at.to_zoned_datetime(zone.clone());
    let time = format!("{:02}:{:02}", local.hour(), local.minute());
    let today = now.to_zoned_datetime(zone.clone()).date();
    (local.date(), time, today)
}

fn days_apart(day: Date, today: Date) -> i64 {
    today
        .since(day)
        .map_or(0, |span| i64::from(span.get_days()))
}

/// "Mar 4".
fn month_day(day: Date) -> String {
    let month = short_month_name(u8::try_from(day.month()).unwrap_or(12));
    trf("{month} {day}", &[("month", &month), ("day", &day.day())])
}

#[cfg(test)]
mod tests {
    use rg_model::NodeId;
    use rg_store::RestoredResume;

    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn sizes_take_the_largest_unit_that_keeps_one_or_more() {
        assert_eq!(byte_size(0), "0 B");
        assert_eq!(byte_size(999), "999 B");
        assert_eq!(byte_size(2_140_000), "2.1 MB");
        assert_eq!(byte_size(48_000), "48 KB");
        assert_eq!(byte_size(3_000_000_000_000_000), "3000 TB");
    }

    #[test]
    fn the_data_folder_is_summed_up_with_its_counts_and_size() {
        let stats = StoreStats {
            resumes: 1,
            versions: 7,
            bytes: 2_140_000,
            snapshots: 30,
        };
        assert_eq!(
            storage_summary(&stats),
            "1 resume · 7 versions · 2.1 MB · 30 history snapshots. Plain JSON files plus \
             photos, readable without this app."
        );
    }

    #[test]
    fn times_are_said_as_today_yesterday_or_the_date() {
        let now = at("2026-12-09T15:00:00Z");
        let zone = TimeZone::UTC;
        assert_eq!(
            last_backup_when(at("2026-12-09T08:05:00Z"), now, &zone),
            "today, 08:05"
        );
        assert_eq!(
            checked_when(at("2026-12-08T19:36:00Z"), now, &zone),
            "yesterday at 19:36"
        );
        assert_eq!(
            checked_when(at("2026-03-04T19:36:00Z"), now, &zone),
            "on Mar 4 at 19:36"
        );
        assert_eq!(
            last_backup_when(at("2026-03-04T19:36:00Z"), now, &zone),
            "Mar 4, 19:36"
        );
    }

    fn restored(id: &str) -> RestoredResume {
        RestoredResume {
            id: NodeId::parse(id).unwrap(),
            name: "Alex".to_owned(),
        }
    }

    #[test]
    fn a_restore_says_what_it_added_replaced_and_could_not_read() {
        let restore = BackupRestore {
            added: vec![restored("resumeaaaa"), restored("resumebbbb")],
            replaced: vec![restored("resumecccc")],
            unreadable: vec!["broken.json".to_owned()],
        };
        assert_eq!(
            restore_summary(&restore),
            "Restored: 2 resumes added, 1 resume replaced (its earlier state is in the \
             history). 1 file could not be read."
        );
        assert_eq!(
            restore_summary(&BackupRestore::default()),
            "The backup holds nothing new."
        );
    }
}
