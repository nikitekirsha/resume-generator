//! Moving around the open resume without changing it: the next or previous version and
//! language, the sections "Add section" offers, and the time on the workspace's clock.

use jiff::Timestamp;
use rg_model::{LangTag, NodeId, PartialDate, SectionKind};

use crate::session::Session;

/// The kinds of section in the order "Add section" lists them; all but the free text and list
/// appear once in a resume.
const ADDABLE: [SectionKind; 12] = [
    SectionKind::Summary,
    SectionKind::Experience,
    SectionKind::Education,
    SectionKind::Skills,
    SectionKind::Languages,
    SectionKind::Projects,
    SectionKind::Certifications,
    SectionKind::Publications,
    SectionKind::Volunteering,
    SectionKind::Awards,
    SectionKind::TextBlock,
    SectionKind::ItemList,
];

/// The item `step` places after `open` in `items`, going round at either end; `None` when
/// there is nothing else to go to.
fn neighbour<T: PartialEq + Clone>(items: &[T], open: &T, step: isize) -> Option<T> {
    if items.len() < 2 {
        return None;
    }
    let at = items.iter().position(|item| item == open)?;
    let len = isize::try_from(items.len()).ok()?;
    let at = isize::try_from(at).ok()?;
    let next = usize::try_from((at + step).rem_euclid(len)).ok()?;
    items.get(next).cloned()
}

/// Where `dragged` goes when it is dropped on `target` in a list in `order`: the item it goes in
/// front of, `None` for the end. Dropped on an item below, it lands after that item; on one
/// above, before it. `None` when it is dropped on itself or either is not in the list.
pub fn drop_before<T: PartialEq + Clone>(
    order: &[T],
    dragged: &T,
    target: &T,
) -> Option<Option<T>> {
    let from = order.iter().position(|item| item == dragged)?;
    let to = order.iter().position(|item| item == target)?;
    match from.cmp(&to) {
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Less => Some(order.get(to + 1).cloned()),
        std::cmp::Ordering::Greater => Some(Some(target.clone())),
    }
}

impl Session {
    /// The time on the clock the workspace was opened with, for [`Session::flush_if_due`] and
    /// [`Session::save_status`].
    pub fn now(&self) -> Timestamp {
        self.shared.clock.now()
    }

    /// Today's year and month on the workspace's clock, as dates are read against it.
    pub fn today(&self) -> PartialDate {
        crate::time::today(self.now())
    }

    /// The version `step` places after the open one in the list (−1 is the previous one), going
    /// round at either end; `None` when the resume has one version.
    pub fn neighbour_version(&self, step: isize) -> Option<NodeId> {
        let ids: Vec<NodeId> = self.resume.versions.iter().map(|v| v.id.clone()).collect();
        neighbour(&ids, &self.version, step)
    }

    /// The language `step` places after the open one, the main language first, going round;
    /// `None` when the resume has one language.
    pub fn neighbour_language(&self, step: isize) -> Option<LangTag> {
        let languages: Vec<LangTag> = self.resume.languages.all().cloned().collect();
        neighbour(&languages, &self.lang, step)
    }

    /// The kinds of section "Add section" offers, in its order: every kind the resume does
    /// not have yet, and the free text and list always.
    pub fn addable_sections(&self) -> Vec<SectionKind> {
        ADDABLE
            .into_iter()
            .filter(|kind| kind.repeats() || !self.resume.sections.iter().any(|s| s.kind == *kind))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use rg_model::fixtures::alex_morgan;
    use rg_store::TestClock;

    use super::*;
    use crate::intent::{Intent, VersionStart};
    use crate::workspace::Workspace;

    fn session() -> (tempfile::TempDir, Session) {
        let dir = tempfile::tempdir().unwrap();
        let clock = TestClock::new("2026-11-21T12:00:00Z".parse().unwrap());
        let workspace = Workspace::open(dir.path().join("data"), clock).unwrap();
        let id = workspace.create_from_draft(alex_morgan()).unwrap();
        let session = workspace.open_session(&id).unwrap();
        (dir, session)
    }

    #[test]
    fn the_next_version_goes_round_to_the_first() {
        let (_dir, mut session) = session();
        let first = session.version().clone();
        session
            .apply(Intent::CreateVersion {
                name: "Platform".to_owned(),
                start: VersionStart::Everything,
                job_text: None,
            })
            .unwrap();
        let last = session.version().clone();
        assert_ne!(first, last);
        assert_eq!(session.neighbour_version(1), Some(first.clone()));
        session.select_version(&first).unwrap();
        assert_eq!(session.neighbour_version(-1), Some(last));
    }

    #[test]
    fn the_next_language_goes_round_to_the_main_one() {
        let (_dir, mut session) = session();
        let languages: Vec<LangTag> = session.resume().languages.all().cloned().collect();
        assert!(
            languages.len() > 1,
            "the sample is written in two languages"
        );
        assert_eq!(session.language(), &languages[0]);
        assert_eq!(session.neighbour_language(1), Some(languages[1].clone()));
        let last = languages[languages.len() - 1].clone();
        assert_eq!(session.neighbour_language(-1), Some(last.clone()));
        session.select_language(&last).unwrap();
        assert_eq!(session.neighbour_language(1), Some(languages[0].clone()));
    }

    #[test]
    fn a_dropped_item_lands_on_the_place_of_the_item_it_was_dropped_on() {
        let order = ["a", "b", "c", "d"];
        assert_eq!(drop_before(&order, &"a", &"c"), Some(Some("d")));
        assert_eq!(drop_before(&order, &"a", &"d"), Some(None));
        assert_eq!(drop_before(&order, &"d", &"b"), Some(Some("b")));
        assert_eq!(drop_before(&order, &"b", &"b"), None);
        assert_eq!(drop_before(&order, &"x", &"b"), None);
    }

    #[test]
    fn add_section_offers_a_kind_the_resume_has_only_while_it_is_missing_and_free_ones_always() {
        let (_dir, mut session) = session();
        let offered = session.addable_sections();
        assert!(!offered.contains(&SectionKind::Experience));
        assert!(!offered.contains(&SectionKind::Projects));
        assert!(offered.contains(&SectionKind::Volunteering));
        assert!(offered.contains(&SectionKind::TextBlock));
        assert!(offered.contains(&SectionKind::ItemList));
        let experience = session
            .resume()
            .sections
            .iter()
            .find(|s| s.kind == SectionKind::Experience)
            .map(|s| s.id.clone())
            .unwrap();
        session.apply(Intent::Remove { node: experience }).unwrap();
        assert!(
            session
                .addable_sections()
                .contains(&SectionKind::Experience)
        );
    }
}
