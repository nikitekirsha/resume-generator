//! The version history as its dialog lists it: the saved states grouped by day, each with its
//! name and the line under it, and what a state differs in from now.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use rg_i18n::{tr, trf, trn};
use rg_store::{SnapshotId, SnapshotInfo, SnapshotReason};

use crate::dates::month_name;
use crate::diff::DiffSummary;
use crate::error::Result;
use crate::session::Session;

/// The saved states of one day, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryDay {
    /// "Today", "Yesterday", "December 6", or in another year "December 6, 2025".
    pub label: String,
    /// The states kept that day.
    pub states: Vec<HistoryState>,
}

/// A saved state as a row of the history lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryState {
    /// Names the state for previews and restores.
    pub id: SnapshotId,
    /// Why it was kept: "Before an export".
    pub title: String,
    /// The time and what it was kept with: "14:36 · PDF, Senior".
    pub meta: String,
    /// How the question before a restore names it: "Saved · today 12:10".
    pub quoted: String,
}

impl Session {
    /// The saved states of this resume grouped by day as of now, in `zone`, newest first.
    pub fn history_days(&self, zone: &TimeZone, marked_with: &str) -> Result<Vec<HistoryDay>> {
        Ok(history_days(
            &self.history()?,
            self.now(),
            zone,
            marked_with,
        ))
    }
}

/// Groups `states` (newest first) by the day they were kept in `zone`, as of `now`.
pub fn history_days(
    states: &[SnapshotInfo],
    now: Timestamp,
    zone: &TimeZone,
    marked_with: &str,
) -> Vec<HistoryDay> {
    let today = now.to_zoned_datetime(zone.clone()).date();
    let mut days: Vec<HistoryDay> = Vec::new();
    for state in states {
        let kept = state.created.to_zoned_datetime(zone.clone());
        let label = day_label(kept.date(), today);
        let time = format!("{:02}:{:02}", kept.hour(), kept.minute());
        let title = snapshot_title(state.reason);
        let detail = state
            .detail
            .clone()
            .filter(|detail| !detail.is_empty())
            .unwrap_or_else(|| default_detail(state.reason, marked_with));
        let when = match days_apart(kept.date(), today) {
            0 => tr("today").into_owned(),
            1 => tr("yesterday").into_owned(),
            _ => date_label(kept.date(), today),
        };
        let row = HistoryState {
            id: state.id.clone(),
            meta: format!("{time} · {detail}"),
            quoted: trf(
                "\"{state} · {when} {time}\"",
                &[("state", &title), ("when", &when), ("time", &time)],
            ),
            title,
        };
        match days.last_mut() {
            Some(day) if day.label == label => day.states.push(row),
            _ => days.push(HistoryDay {
                label,
                states: vec![row],
            }),
        }
    }
    days
}

/// The line after the name of a state that was kept without one: how it was kept.
fn default_detail(reason: SnapshotReason, marked_with: &str) -> String {
    match reason {
        SnapshotReason::Marked if marked_with.is_empty() => tr("by hand").into_owned(),
        SnapshotReason::Marked => trf("Marked with {shortcut}", &[("shortcut", &marked_with)]),
        _ => tr("automatic").into_owned(),
    }
}

/// The name of a state kept for `reason`.
pub fn snapshot_title(reason: SnapshotReason) -> String {
    match reason {
        SnapshotReason::BeforeExport => tr("Before an export"),
        SnapshotReason::AgentChanges => tr("Agent changes accepted"),
        SnapshotReason::Marked => tr("Saved"),
        SnapshotReason::BeforeRestore => tr("Before restoring a state"),
        SnapshotReason::ChangedElsewhere => tr("Changed in another window"),
        SnapshotReason::Autosaved => tr("Autosaved"),
    }
    .into_owned()
}

impl DiffSummary {
    /// What a saved state differs in from now: "Differs from now: 2 bullets, 1 skill", or
    /// "Same as now".
    pub fn describe(&self) -> String {
        let count = |n: usize| n as u64;
        let mut parts = Vec::new();
        if self.bullets > 0 {
            parts.push(trn(
                count(self.bullets),
                "{count} bullet",
                "{count} bullets",
                &[],
            ));
        }
        if self.entries > 0 {
            parts.push(trn(
                count(self.entries),
                "{count} entry",
                "{count} entries",
                &[],
            ));
        }
        if self.skills > 0 {
            parts.push(trn(
                count(self.skills),
                "{count} skill",
                "{count} skills",
                &[],
            ));
        }
        if self.sections > 0 {
            parts.push(trn(
                count(self.sections),
                "{count} section",
                "{count} sections",
                &[],
            ));
        }
        if self.texts > 0 {
            parts.push(trn(count(self.texts), "{count} text", "{count} texts", &[]));
        }
        if self.versions > 0 {
            parts.push(trn(
                count(self.versions),
                "{count} version",
                "{count} versions",
                &[],
            ));
        }
        if self.languages > 0 {
            parts.push(trn(
                count(self.languages),
                "{count} language",
                "{count} languages",
                &[],
            ));
        }
        if parts.is_empty() {
            return tr("Same as now").into_owned();
        }
        trf("Differs from now: {parts}", &[("parts", &parts.join(", "))])
    }
}

/// How many days `day` lies before `today`.
fn days_apart(day: Date, today: Date) -> i64 {
    today
        .since(day)
        .map_or(0, |span| i64::from(span.get_days()))
}

/// "Today", "Yesterday" or the date of `day`.
fn day_label(day: Date, today: Date) -> String {
    match days_apart(day, today) {
        0 => tr("Today").into_owned(),
        1 => tr("Yesterday").into_owned(),
        _ => date_label(day, today),
    }
}

/// "December 6", or "December 6, 2025" in another year than `today`'s.
fn date_label(day: Date, today: Date) -> String {
    let month = month_name(u8::try_from(day.month()).unwrap_or(12));
    let date = trf("{month} {day}", &[("month", &month), ("day", &day.day())]);
    if day.year() == today.year() {
        date
    } else {
        trf("{date}, {year}", &[("date", &date), ("year", &day.year())])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(id: &str, at: &str, reason: SnapshotReason, detail: Option<&str>) -> SnapshotInfo {
        SnapshotInfo {
            id: SnapshotId::new(id),
            reason,
            detail: detail.map(str::to_owned),
            created: at.parse().unwrap(),
            size: 1,
        }
    }

    #[test]
    fn states_are_grouped_under_today_yesterday_and_their_date() {
        let states = [
            state(
                "c",
                "2026-12-09T14:02:00Z",
                SnapshotReason::BeforeExport,
                Some("PDF, Senior"),
            ),
            state(
                "b",
                "2026-12-09T09:12:00Z",
                SnapshotReason::BeforeRestore,
                None,
            ),
            state("a", "2026-12-08T18:15:00Z", SnapshotReason::Marked, None),
            state("z", "2026-12-06T08:00:00Z", SnapshotReason::Marked, None),
            state("y", "2025-11-21T08:00:00Z", SnapshotReason::Marked, None),
        ];
        let days = history_days(
            &states,
            "2026-12-09T16:00:00Z".parse().unwrap(),
            &TimeZone::UTC,
            "Ctrl+S",
        );
        let labels: Vec<&str> = days.iter().map(|day| day.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Today", "Yesterday", "December 6", "November 21, 2025"]
        );
        let today = &days[0].states;
        assert_eq!(today.len(), 2);
        assert_eq!(today[0].title, "Before an export");
        assert_eq!(today[0].meta, "14:02 · PDF, Senior");
        assert_eq!(today[1].meta, "09:12 · automatic");
        assert_eq!(days[1].states[0].quoted, "\"Saved · yesterday 18:15\"");
        assert_eq!(days[1].states[0].meta, "18:15 · Marked with Ctrl+S");
    }

    #[test]
    fn a_state_marked_while_marking_has_no_keys_says_it_was_kept_by_hand() {
        let states = [state(
            "a",
            "2026-12-09T08:00:00Z",
            SnapshotReason::Marked,
            None,
        )];
        let days = history_days(
            &states,
            "2026-12-09T10:00:00Z".parse().unwrap(),
            &TimeZone::UTC,
            "",
        );
        assert_eq!(days[0].states[0].meta, "08:00 · by hand");
    }

    #[test]
    fn days_follow_the_time_zone_of_the_computer() {
        let states = [state(
            "a",
            "2026-12-08T23:30:00Z",
            SnapshotReason::Autosaved,
            None,
        )];
        let zone = TimeZone::fixed(jiff::tz::offset(2));
        let days = history_days(
            &states,
            "2026-12-09T10:00:00Z".parse().unwrap(),
            &zone,
            "⌘S",
        );
        assert_eq!(days[0].label, "Today");
        assert_eq!(days[0].states[0].meta, "01:30 · automatic");
    }

    #[test]
    fn a_difference_names_what_changed_or_says_it_is_the_same() {
        assert_eq!(DiffSummary::default().describe(), "Same as now");
        let summary = DiffSummary {
            bullets: 2,
            skills: 1,
            ..DiffSummary::default()
        };
        assert_eq!(summary.describe(), "Differs from now: 2 bullets, 1 skill");
    }
}
