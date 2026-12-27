//! A card of the library: what it is called, the line under its title and what can be done
//! with it.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use rg_i18n::{tr, trf, trn};
use rg_model::NodeId;

use crate::dates::short_month_name;
use crate::workspace::LibraryItem;

/// Something the card of a resume or a damaged file offers, in the order its menu lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAction {
    /// Opens the resume in the editor.
    Open,
    /// Asks for a new name.
    Rename,
    /// Copies the resume as "<title> copy".
    Duplicate,
    /// Writes the PDF of the resume into the PDF folder.
    ExportPdf,
    /// Writes a JSON copy of the resume into the exports folder.
    DownloadJson,
    /// Shows the file in the file manager.
    ShowFile,
    /// Lists the saved states of a damaged resume, to put one in place of its file.
    RestoreSavedState,
    /// Moves the resume to "Archived".
    Archive,
    /// Brings an archived resume back to "All resumes".
    Unarchive,
    /// Moves the resume to the trash, after asking.
    MoveToTrash,
}

impl CardAction {
    /// Whether the action changes where the resume is rather than working on it: the menu puts
    /// these after a separator.
    pub fn is_housekeeping(self) -> bool {
        matches!(self, Self::Archive | Self::Unarchive | Self::MoveToTrash)
    }
}

impl LibraryItem {
    /// Tells one card from another: the id, or the file name of a damaged file whose id is
    /// unknown.
    pub fn key(&self) -> String {
        match self {
            Self::Resume(resume) => resume.id.to_string(),
            Self::Damaged { file, id } => id
                .as_ref()
                .map_or_else(|| file.clone(), ToString::to_string),
        }
    }

    /// The id of the resume, when it is known.
    pub fn id(&self) -> Option<&NodeId> {
        match self {
            Self::Resume(resume) => Some(&resume.id),
            Self::Damaged { id, .. } => id.as_ref(),
        }
    }

    /// The title of the card: the resume's name, or the damaged file's.
    pub fn name(&self) -> String {
        match self {
            Self::Resume(resume) => resume.name.clone(),
            Self::Damaged { file, .. } => file.clone(),
        }
    }

    /// Whether an agent's proposal for the resume waits for review.
    pub fn proposal_waiting(&self) -> bool {
        matches!(self, Self::Resume(resume) if resume.proposal_waiting)
    }

    /// The file inside the data folder.
    pub fn file(&self) -> &str {
        match self {
            Self::Resume(resume) => &resume.file,
            Self::Damaged { file, .. } => file,
        }
    }

    /// What Return and a double click do: open a resume. `None` for a file that cannot be
    /// opened.
    pub fn primary_action(&self) -> Option<CardAction> {
        match self {
            Self::Resume(_) => Some(CardAction::Open),
            Self::Damaged { .. } => None,
        }
    }

    /// The menu of the card, in order. A damaged file can be shown and, with a known id,
    /// restored or trashed.
    pub fn actions(&self) -> Vec<CardAction> {
        use CardAction::{
            Archive, DownloadJson, Duplicate, ExportPdf, MoveToTrash, Open, Rename,
            RestoreSavedState, ShowFile, Unarchive,
        };
        match self {
            Self::Resume(resume) => vec![
                Open,
                Rename,
                Duplicate,
                ExportPdf,
                DownloadJson,
                ShowFile,
                if resume.archived { Unarchive } else { Archive },
                MoveToTrash,
            ],
            Self::Damaged { id: Some(_), .. } => vec![RestoreSavedState, ShowFile, MoveToTrash],
            Self::Damaged { id: None, .. } => vec![ShowFile],
        }
    }

    /// The line under the title: "3 versions · Edited today", "Can't be opened".
    /// `now` and `zone` say what today is.
    pub fn meta(&self, now: Timestamp, zone: &TimeZone) -> String {
        match self {
            Self::Resume(resume) => {
                let versions = trn(
                    resume.versions.len() as u64,
                    "{count} version",
                    "{count} versions",
                    &[],
                );
                format!("{versions} · {}", edited_when(resume.modified, now, zone))
            }
            Self::Damaged { .. } => tr("Can't be opened").into_owned(),
        }
    }

    /// The names of the versions, as the card's tooltip lists them: "Senior, Startup".
    pub fn version_names(&self) -> Option<String> {
        match self {
            Self::Resume(resume) if !resume.versions.is_empty() => Some(
                resume
                    .versions
                    .iter()
                    .map(|version| version.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            _ => None,
        }
    }
}

/// When a resume was last saved, as a card says it: "Edited today", "Edited yesterday", then
/// the date alone, "12 Nov", and for another year "12 Nov 2025".
pub fn edited_when(modified: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let day = modified.to_zoned_datetime(zone.clone()).date();
    let today = now.to_zoned_datetime(zone.clone()).date();
    let yesterday = today.yesterday().ok();
    if day == today {
        return tr("Edited today").into_owned();
    }
    if Some(day) == yesterday {
        return tr("Edited yesterday").into_owned();
    }
    day_and_month(day, today)
}

/// A day as the library writes it: "12 Nov", and for another year than `today`'s "12 Nov 2025".
pub(crate) fn day_and_month(day: Date, today: Date) -> String {
    let month = short_month_name(u8::try_from(day.month()).unwrap_or(12));
    if day.year() == today.year() {
        trf("{day} {month}", &[("day", &day.day()), ("month", &month)])
    } else {
        trf(
            "{day} {month} {year}",
            &[
                ("day", &day.day()),
                ("month", &month),
                ("year", &day.year()),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::{ResumeListing, VersionListing};

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn resume(archived: bool) -> LibraryItem {
        LibraryItem::Resume(ResumeListing {
            id: NodeId::parse("resumeaaaa").unwrap(),
            name: "Alex Morgan".to_owned(),
            file: "alex-morgan.json".to_owned(),
            modified: at("2026-11-20T10:00:00Z"),
            size: 10,
            versions: vec![
                VersionListing {
                    id: NodeId::parse("vrsnaaaaaa").unwrap(),
                    name: "Senior".to_owned(),
                    score: 80,
                },
                VersionListing {
                    id: NodeId::parse("vrsnbbbbbb").unwrap(),
                    name: "Startup".to_owned(),
                    score: 70,
                },
            ],
            archived,
            last_opened: None,
            proposal_waiting: false,
        })
    }

    #[test]
    fn a_resume_card_offers_every_action_and_trash_last() {
        use CardAction::*;
        assert_eq!(
            resume(false).actions(),
            [
                Open,
                Rename,
                Duplicate,
                ExportPdf,
                DownloadJson,
                ShowFile,
                Archive,
                MoveToTrash
            ]
        );
        assert!(resume(true).actions().contains(&Unarchive));
        assert_eq!(resume(false).primary_action(), Some(Open));
    }

    #[test]
    fn a_damaged_file_with_a_known_id_can_be_restored_and_trashed_otherwise_only_shown() {
        let known = LibraryItem::Damaged {
            file: "x.json".to_owned(),
            id: Some(NodeId::parse("resumebbbb").unwrap()),
        };
        let unknown = LibraryItem::Damaged {
            file: "y.json".to_owned(),
            id: None,
        };
        assert_eq!(
            known.actions(),
            [
                CardAction::RestoreSavedState,
                CardAction::ShowFile,
                CardAction::MoveToTrash
            ]
        );
        assert_eq!(unknown.actions(), [CardAction::ShowFile]);
        assert_eq!(unknown.key(), "y.json");
        assert_eq!(known.primary_action(), None);
    }

    #[test]
    fn the_meta_line_counts_versions_and_says_when() {
        let utc = TimeZone::UTC;
        assert_eq!(
            resume(false).meta(at("2026-11-20T18:00:00Z"), &utc),
            "2 versions · Edited today"
        );
        assert_eq!(
            resume(false).meta(at("2026-11-21T08:00:00Z"), &utc),
            "2 versions · Edited yesterday"
        );
        assert_eq!(
            resume(false).meta(at("2026-12-09T08:00:00Z"), &utc),
            "2 versions · 20 Nov"
        );
        assert_eq!(
            resume(false).meta(at("2027-01-09T08:00:00Z"), &utc),
            "2 versions · 20 Nov 2026"
        );
    }

    #[test]
    fn today_is_the_day_of_the_persons_time_zone() {
        let tokyo = TimeZone::get("Asia/Tokyo").unwrap();
        // 10:00 UTC on the 20th is 19:00 in Tokyo; 16:00 UTC is already the 21st there.
        assert_eq!(
            edited_when(
                at("2026-11-20T10:00:00Z"),
                at("2026-11-20T16:00:00Z"),
                &tokyo
            ),
            "Edited yesterday"
        );
    }

    #[test]
    fn the_tooltip_lists_the_version_names() {
        assert_eq!(
            resume(false).version_names().as_deref(),
            Some("Senior, Startup")
        );
    }
}
