//! The Trash of the library: deleted resumes, when each goes for good, putting one back and
//! deleting one at once.

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use rg_i18n::{tr, trf, trn};
use rg_model::NodeId;
use rg_store::{TRASH_RETENTION_DAYS, TrashedResume};

use crate::error::Result;
use crate::library_card::day_and_month;
use crate::workspace::Workspace;

/// What the agent reads about a proposal whose resume went to the Trash.
const LEFT_FOR_THE_TRASH: &str =
    "the person moved the resume to the Trash, so the proposal ended without being applied";

/// A deleted resume as the Trash lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrashListing {
    /// The resume.
    pub id: NodeId,
    /// The name it had in the library.
    pub name: String,
    /// When it was moved to the trash.
    pub deleted: Timestamp,
}

impl TrashListing {
    fn of(trashed: TrashedResume) -> Self {
        Self {
            id: trashed.id,
            name: trashed.name,
            deleted: trashed.deleted_at,
        }
    }

    /// When the resume is deleted for good: 30 days after it was moved to the trash, at the
    /// first start of the application after that.
    pub fn removed_at(&self) -> Timestamp {
        let kept = SignedDuration::from_hours(24 * i64::from(TRASH_RETENTION_DAYS));
        self.deleted.checked_add(kept).unwrap_or(Timestamp::MAX)
    }

    /// The line under the name: "Deleted today · Removed in 30 days". `now` and `zone` say what
    /// today is.
    pub fn meta(&self, now: Timestamp, zone: &TimeZone) -> String {
        format!(
            "{} · {}",
            deleted_when(self.deleted, now, zone),
            removed_in(self.removed_at(), now)
        )
    }
}

/// When a resume was deleted: "Deleted today", "Deleted yesterday", "Deleted 12 Nov".
fn deleted_when(deleted: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let day = deleted.to_zoned_datetime(zone.clone()).date();
    let today = now.to_zoned_datetime(zone.clone()).date();
    if day == today {
        return tr("Deleted today").into_owned();
    }
    if Some(day) == today.yesterday().ok() {
        return tr("Deleted yesterday").into_owned();
    }
    trf("Deleted {date}", &[("date", &day_and_month(day, today))])
}

/// How long a resume stays in the trash: "Removed in 3 days", in whole days rounded up.
fn removed_in(removed: Timestamp, now: Timestamp) -> String {
    let hours = removed.duration_since(now).as_hours();
    if hours <= 0 {
        return tr("Removed at the next start").into_owned();
    }
    let days = hours.unsigned_abs().div_ceil(24);
    trn(
        days,
        "Removed in {count} day",
        "Removed in {count} days",
        &[],
    )
}

impl Workspace {
    /// Moves a resume to the trash, where it stays 30 days. Works for a damaged file too. An
    /// agent's proposal waiting for it ends unapplied.
    pub fn move_to_trash(&self, id: &NodeId) -> Result<()> {
        let _writing = self.writes.enter()?;
        self.store.trash(id)?;
        self.end_proposal_for(id, LEFT_FOR_THE_TRASH);
        Ok(())
    }

    /// The Trash, the most recently deleted first.
    pub fn trash(&self) -> Result<Vec<TrashListing>> {
        Ok(self
            .store
            .trashed()?
            .into_iter()
            .map(TrashListing::of)
            .collect())
    }

    /// Puts a resume back into the library; returns its file name.
    pub fn restore_from_trash(&self, id: &NodeId) -> Result<String> {
        let _writing = self.writes.enter()?;
        Ok(self.store.restore_from_trash(id)?)
    }

    /// Deletes a resume in the trash for good, with its version history.
    pub fn delete_from_trash(&self, id: &NodeId) -> Result<()> {
        let _writing = self.writes.enter()?;
        self.store.delete_from_trash(id)?;
        self.end_proposal_for(id, LEFT_FOR_THE_TRASH);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn deleted(when: &str) -> TrashListing {
        TrashListing {
            id: NodeId::parse("resumeaaaa").unwrap(),
            name: "Alex Morgan".to_owned(),
            deleted: at(when),
        }
    }

    #[test]
    fn the_meta_line_says_when_it_was_deleted_and_when_it_goes() {
        let utc = TimeZone::UTC;
        let trashed = deleted("2026-11-20T10:00:00Z");
        assert_eq!(
            trashed.meta(at("2026-11-20T18:00:00Z"), &utc),
            "Deleted today · Removed in 30 days"
        );
        assert_eq!(
            trashed.meta(at("2026-11-21T08:00:00Z"), &utc),
            "Deleted yesterday · Removed in 30 days"
        );
        assert_eq!(
            trashed.meta(at("2026-12-19T12:00:00Z"), &utc),
            "Deleted 20 Nov · Removed in 1 day"
        );
        assert_eq!(
            trashed.meta(at("2026-12-21T12:00:00Z"), &utc),
            "Deleted 20 Nov · Removed at the next start"
        );
    }
}
