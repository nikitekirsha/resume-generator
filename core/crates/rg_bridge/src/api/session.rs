//! One open resume.

use std::sync::MutexGuard;

use std::path::Path;

use rg_model::{FieldRef, LangTag};
use rg_scene::Point;
use rg_scene::hit::{TextPosition, caret, hit_test_on_line, selection};
use rg_session::{Clock, Intent, NewContent, Session, SharedSession, SystemClock, TextTarget};

use super::editing::{
    BulletPlacementView, EditableFieldView, PageRectView, TextHitView, TextTargetView, on_page,
};

use super::error::BridgeError;
use super::inspector::{
    CheckReportView, DesignPatchView, DesignView, ExportedFileView, ExportedPdfView,
    IncludedTreeView, KeywordMatchView, LanguagesView, UntranslatedView, design_of, languages_of,
};
use super::on_page::{
    ContactInput, ContactView, DateFieldView, EntryDatesView, PageBlocksView, SectionInfoView,
    TagKindView, TagLineView,
};
use super::views::{
    ChangeView, CheckSummary, FlushOutcome, HistoryLabelsView, OutlineView, PageSnapshot,
    SaveStatusView, SectionKindView, StatusBarView, count, number, parse_id,
};

/// An open resume. Calls on one session run one at a time.
#[flutter_rust_bridge::frb(opaque)]
pub struct ResumeSession {
    inner: SharedSession,
}

impl ResumeSession {
    pub(crate) fn new(session: SharedSession) -> Self {
        Self { inner: session }
    }

    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, Session>, BridgeError> {
        self.inner
            .lock()
            .map_err(|_| BridgeError::session_poisoned())
    }

    pub(crate) fn apply(&self, intent: Intent) -> Result<ChangeView, BridgeError> {
        Ok(self.lock()?.apply(intent)?.into())
    }

    /// The laid-out document of the open version with the facts about it.
    pub fn page(&self) -> Result<PageSnapshot, BridgeError> {
        let mut session = self.lock()?;
        let document_revision = number(session.document_revision());
        let layout = session.page();
        let scene_json = serde_json::to_string(&layout.document)
            .map_err(|error| BridgeError::core(error.to_string()))?;
        Ok(PageSnapshot {
            scene_json,
            pages: count(layout.report.pages),
            words: count(layout.report.words),
            fit: layout.report.fit,
            overflowing_fields: count(layout.report.overflowing_fields.len()),
            document_revision,
        })
    }

    /// The outline: contacts, sections and versions with their scores.
    pub fn outline(&self) -> Result<OutlineView, BridgeError> {
        Ok(self.lock()?.outline().into())
    }

    /// The status bar: save status, pages, words and screening score.
    pub fn status_bar(&self) -> Result<StatusBarView, BridgeError> {
        let mut session = self.lock()?;
        Ok(session.status_bar(SystemClock.now()).into())
    }

    /// The screening check of the open version in numbers.
    pub fn check_summary(&self) -> Result<CheckSummary, BridgeError> {
        let mut session = self.lock()?;
        let report = session.check();
        Ok(CheckSummary {
            score: report.score,
            ready: report.ready,
            errors: count(report.errors.len()),
            hints: count(report.hints.len()),
            passes: count(report.passes.len()),
        })
    }

    /// The screening check of the open version with its findings.
    pub fn check_report(&self) -> Result<CheckReportView, BridgeError> {
        let mut session = self.lock()?;
        Ok(CheckReportView::from(session.check()))
    }

    /// The design of the open version.
    pub fn design(&self) -> Result<DesignView, BridgeError> {
        Ok(design_of(&*self.lock()?))
    }

    /// Changes the design of the open version; the page is laid out again.
    pub fn set_design(&self, patch: DesignPatchView) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::SetDesign(patch.into_patch()))
    }

    /// The languages of the resume and the open one.
    pub fn languages(&self) -> Result<LanguagesView, BridgeError> {
        Ok(languages_of(&*self.lock()?))
    }

    /// Switches the editing language.
    pub fn select_language(&self, language: String) -> Result<ChangeView, BridgeError> {
        let tag = LangTag::parse(&language)?;
        Ok(self.lock()?.select_language(&tag)?.into())
    }

    /// The texts the open language lacks; `None` for the main language and when nothing is missing.
    pub fn untranslated(&self) -> Result<Option<UntranslatedView>, BridgeError> {
        Ok(self.lock()?.untranslated().map(|missing| UntranslatedView {
            language: missing.language.as_str().to_owned(),
            count: count(missing.fields.len()),
        }))
    }

    /// The "Included in" tree of the open version, flattened.
    pub fn included_tree(&self) -> Result<IncludedTreeView, BridgeError> {
        Ok(self.lock()?.included_tree().into())
    }

    /// The job post of the open version; empty when there is none.
    pub fn job_text(&self) -> Result<String, BridgeError> {
        let session = self.lock()?;
        Ok(session
            .resume()
            .version(session.version())
            .and_then(|version| version.job.as_ref())
            .map(|job| job.text.clone())
            .unwrap_or_default())
    }

    /// Sets the job post of the open version; an empty text removes it. Typing is one undo step.
    pub fn set_job_text(&self, text: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::SetJobText { text })
    }

    /// How the open version matches its job post; `None` when it has none.
    pub fn keyword_match(&self) -> Result<Option<KeywordMatchView>, BridgeError> {
        let mut session = self.lock()?;
        Ok(session.keyword_match().map(KeywordMatchView::from))
    }

    /// Writes the PDF of the open version into `folder` under the name the export template
    /// gives it. Fails with kind `NotReady` while the screening check has errors.
    pub fn export_pdf(&self, folder: String) -> Result<ExportedPdfView, BridgeError> {
        let mut session = self.lock()?;
        let options = session.export_options();
        let file_name = session.pdf_file_name(&options);
        let path = Path::new(&folder).join(&file_name);
        session.export_pdf_to(&path, &options)?;
        Ok(ExportedPdfView {
            file_name,
            path: path.display().to_string(),
        })
    }

    /// Writes a JSON copy of the whole resume, every version and language, into `folder`.
    pub fn export_json(&self, folder: String) -> Result<ExportedFileView, BridgeError> {
        let session = self.lock()?;
        let file_name = session.json_file_name();
        let path = Path::new(&folder).join(&file_name);
        session.export_json_to(&path)?;
        Ok(ExportedFileView {
            file_name,
            path: path.display().to_string(),
        })
    }

    /// Opens another version of the resume.
    pub fn select_version(&self, version_id: String) -> Result<ChangeView, BridgeError> {
        let version = parse_id(&version_id)?;
        Ok(self.lock()?.select_version(&version)?.into())
    }

    /// Sets a text in the open language: the open version's own text when `own`, else the text
    /// shared by every version. `field` is a field reference as written in the scene's text
    /// sources (`<node id>.<field>`); typing in one field is one undo step.
    pub fn set_text(
        &self,
        field: String,
        value: String,
        own: bool,
    ) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::SetText {
            field: field.parse()?,
            value,
            target: text_target(own),
        })
    }

    /// Adds a bullet next to `anchor` with `text`; the change names it in `created`.
    pub fn insert_bullet(
        &self,
        anchor: String,
        placement: BulletPlacementView,
        text: String,
    ) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::InsertBullet {
            anchor: parse_id(&anchor)?,
            placement: placement.into(),
            text,
        })
    }

    /// Return inside a bullet: it keeps `before`, a new bullet below gets `after`.
    pub fn split_bullet(
        &self,
        bullet: String,
        before: String,
        after: String,
        own: bool,
    ) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::SplitBullet {
            bullet: parse_id(&bullet)?,
            before,
            after,
            target: text_target(own),
        })
    }

    /// Pastes `pasted` between `before` and `after` in a bullet; every line after the first
    /// becomes a bullet, listed in `created`.
    pub fn paste_into_bullet(
        &self,
        bullet: String,
        before: String,
        pasted: String,
        after: String,
        own: bool,
    ) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::PasteIntoBullet {
            bullet: parse_id(&bullet)?,
            before,
            pasted,
            after,
            target: text_target(own),
        })
    }

    /// Deletes a node, such as an empty bullet, from every version.
    pub fn remove_node(&self, node_id: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::Remove {
            node: parse_id(&node_id)?,
        })
    }

    /// The text position under a point of page `page`, in points from the page's top-left
    /// corner; a point beside a line of text maps to the end of that line. `None` when the
    /// point is not on a line of text.
    #[flutter_rust_bridge::frb(sync)]
    pub fn hit_test(&self, page: u32, x: f32, y: f32) -> Result<Option<TextHitView>, BridgeError> {
        let mut session = self.lock()?;
        let layout = session.page();
        Ok(
            hit_test_on_line(&layout.document, page as usize, Point::new(x, y)).map(|hit| {
                TextHitView {
                    page,
                    target: hit.target.into(),
                    offset: hit.offset,
                }
            }),
        )
    }

    /// The caret rectangle before byte `offset` of the text of `target`.
    #[flutter_rust_bridge::frb(sync)]
    pub fn caret_rect(
        &self,
        target: TextTargetView,
        offset: u32,
    ) -> Result<Option<PageRectView>, BridgeError> {
        let position = TextPosition {
            target: target.into_target()?,
            offset,
        };
        let mut session = self.lock()?;
        Ok(caret(&session.page().document, &position).map(on_page))
    }

    /// The rectangles that cover bytes `start..end` of the text of `target`, one per line.
    #[flutter_rust_bridge::frb(sync)]
    pub fn selection_rects(
        &self,
        target: TextTargetView,
        start: u32,
        end: u32,
    ) -> Result<Vec<PageRectView>, BridgeError> {
        let target = target.into_target()?;
        let mut session = self.lock()?;
        Ok(selection(&session.page().document, &target, start, end)
            .into_iter()
            .map(on_page)
            .collect())
    }

    /// A text field as the open version shows it in the open language; `None` when it is not
    /// shown.
    #[flutter_rust_bridge::frb(sync)]
    pub fn editable_field(&self, field: String) -> Result<Option<EditableFieldView>, BridgeError> {
        let field: FieldRef = field.parse()?;
        Ok(self.lock()?.editable_field(&field).map(Into::into))
    }

    /// The text fields of the open version in the order Tab visits them, empty ones included.
    #[flutter_rust_bridge::frb(sync)]
    pub fn field_order(&self) -> Result<Vec<String>, BridgeError> {
        Ok(self
            .lock()?
            .field_order()
            .iter()
            .map(ToString::to_string)
            .collect())
    }

    /// The fields whose text the open version rewrote for itself.
    #[flutter_rust_bridge::frb(sync)]
    pub fn own_fields(&self) -> Result<Vec<String>, BridgeError> {
        Ok(self
            .lock()?
            .own_fields()
            .iter()
            .map(ToString::to_string)
            .collect())
    }

    /// Names the field being edited, or none. The page keeps a line for it while it is empty,
    /// so the caret has a place.
    #[flutter_rust_bridge::frb(sync)]
    pub fn set_editing_field(&self, field: Option<String>) -> Result<(), BridgeError> {
        let field = field.map(|field| field.parse()).transpose()?;
        self.lock()?.set_editing(field);
        Ok(())
    }

    /// Copies an entry with its bullets and keywords below it; the change names the copy.
    pub fn duplicate(&self, node_id: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::Duplicate {
            node: parse_id(&node_id)?,
        })
    }

    /// Moves a node in front of `before`, a node of the same list, or to the end of the list.
    pub fn move_before(
        &self,
        node_id: String,
        before: Option<String>,
    ) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::MoveBefore {
            node: parse_id(&node_id)?,
            before: before.as_deref().map(parse_id).transpose()?,
        })
    }

    /// Adds a section of `kind` right below the section `after`; `None` puts it at the end.
    pub fn insert_section(
        &self,
        kind: SectionKindView,
        after: Option<String>,
    ) -> Result<ChangeView, BridgeError> {
        let index = self.index_after(after)?;
        self.apply(Intent::Insert {
            content: NewContent::Section { kind: kind.into() },
            index,
        })
    }

    /// Adds an empty entry, skill group, language or item to a section right below `after`
    /// (a node of the section; `None` puts it at the end), whatever the section holds; the
    /// change names it. A section of prose takes nothing.
    pub fn add_to_section(
        &self,
        section_id: String,
        after: Option<String>,
    ) -> Result<ChangeView, BridgeError> {
        let section = parse_id(&section_id)?;
        let index = self.index_after(after)?;
        let body = self
            .lock()?
            .section_info(&section)
            .map(|info| info.body)
            .ok_or_else(|| BridgeError::core(format!("{section_id} is not a section")))?;
        let content = match body {
            rg_model::BodyKind::Entries => NewContent::Entry { section },
            rg_model::BodyKind::SkillGroups => NewContent::SkillGroup {
                section,
                label: String::new(),
            },
            rg_model::BodyKind::Languages => NewContent::LanguageItem {
                section,
                language: String::new(),
                level: String::new(),
            },
            rg_model::BodyKind::Items => NewContent::Item {
                section,
                text: String::new(),
            },
            rg_model::BodyKind::Prose => {
                return Err(BridgeError::core(
                    "a text section holds no entries".to_owned(),
                ));
            }
        };
        self.apply(Intent::Insert { content, index })
    }

    fn index_after(&self, node: Option<String>) -> Result<Option<usize>, BridgeError> {
        node.map(|node| {
            let node = parse_id(&node)?;
            self.lock()?
                .index_after(&node)
                .ok_or_else(|| BridgeError::core(format!("{node} is not in a list")))
        })
        .transpose()
    }

    /// Adds a tag to a line: a skill to the group `owner`, a keyword to the entry `owner`, an
    /// item to the section `owner`. `index` is the position; `None` is the end.
    pub fn add_tag(
        &self,
        owner: String,
        kind: TagKindView,
        text: String,
        index: Option<u32>,
    ) -> Result<ChangeView, BridgeError> {
        let owner = parse_id(&owner)?;
        let content = match kind {
            TagKindView::Skills => NewContent::Skill {
                group: owner,
                name: text,
            },
            TagKindView::Keywords => NewContent::Keyword { entry: owner, text },
            TagKindView::Items => NewContent::Item {
                section: owner,
                text,
            },
        };
        self.apply(Intent::Insert {
            content,
            index: index.map(|index| index as usize),
        })
    }

    /// Adds a contact; `None` when a phone number is not a valid number yet.
    pub fn add_contact(&self, input: ContactInput) -> Result<Option<ChangeView>, BridgeError> {
        input
            .new_contact()
            .map(|contact| {
                self.apply(Intent::Insert {
                    content: NewContent::Contact(contact),
                    index: None,
                })
            })
            .transpose()
    }

    /// Sets the value of an email, phone or link contact; `None` when a phone number is not a
    /// valid number yet. Typing coalesces.
    pub fn set_contact(
        &self,
        contact_id: String,
        input: ContactInput,
    ) -> Result<Option<ChangeView>, BridgeError> {
        let contact = parse_id(&contact_id)?;
        input
            .value()
            .map(|value| self.apply(Intent::SetContact { contact, value }))
            .transpose()
    }

    /// Turns a contact into another kind at the same place; `None` when a phone number is not
    /// valid yet. The change names the new contact.
    pub fn replace_contact(
        &self,
        contact_id: String,
        input: ContactInput,
    ) -> Result<Option<ChangeView>, BridgeError> {
        let contact = parse_id(&contact_id)?;
        input
            .new_contact()
            .map(|with| self.apply(Intent::ReplaceContact { contact, with }))
            .transpose()
    }

    /// Types a date of an entry ("mar 21", "3/2021", "now"); something that is not a date is
    /// kept as a draft and the save status reads "Unsaved changes".
    pub fn set_date(
        &self,
        entry_id: String,
        field: DateFieldView,
        text: String,
    ) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::SetDate {
            entry: parse_id(&entry_id)?,
            field: field.into(),
            text,
        })
    }

    /// Shows the items of a section in a row or as bullets.
    pub fn set_items_in_row(
        &self,
        section_id: String,
        in_row: bool,
    ) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::SetItemsDisplay {
            section: parse_id(&section_id)?,
            display: if in_row {
                rg_model::ItemsDisplay::InRow
            } else {
                rg_model::ItemsDisplay::AsBullets
            },
        })
    }

    /// The blocks of the pages: sections, entries, bullets and the contact line, with the text
    /// column of each page.
    #[flutter_rust_bridge::frb(sync)]
    pub fn page_blocks(&self) -> Result<PageBlocksView, BridgeError> {
        Ok(self.lock()?.page_blocks().into())
    }

    /// The dates of an entry and what was typed that is not a date yet.
    #[flutter_rust_bridge::frb(sync)]
    pub fn entry_dates(&self, entry_id: String) -> Result<EntryDatesView, BridgeError> {
        Ok(self.lock()?.entry_dates(&parse_id(&entry_id)?)?.into())
    }

    /// A contact, if it exists.
    #[flutter_rust_bridge::frb(sync)]
    pub fn contact(&self, contact_id: String) -> Result<Option<ContactView>, BridgeError> {
        let session = self.lock()?;
        Ok(session
            .contact(&parse_id(&contact_id)?)
            .map(|contact| ContactView::of(&contact, session.language())))
    }

    /// The line of tags that holds or is owned by a node, as the open version shows it.
    #[flutter_rust_bridge::frb(sync)]
    pub fn tag_line(&self, node_id: String) -> Result<Option<TagLineView>, BridgeError> {
        Ok(self.lock()?.tag_line(&parse_id(&node_id)?).map(Into::into))
    }

    /// The settings of a section.
    #[flutter_rust_bridge::frb(sync)]
    pub fn section_info(&self, section_id: String) -> Result<Option<SectionInfoView>, BridgeError> {
        Ok(self
            .lock()?
            .section_info(&parse_id(&section_id)?)
            .map(Into::into))
    }

    /// Shows or hides a node in the open version.
    pub fn set_included(&self, node_id: String, included: bool) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::SetIncluded {
            node: parse_id(&node_id)?,
            included,
        })
    }

    /// Moves a node one place up.
    pub fn move_up(&self, node_id: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::MoveUp {
            node: parse_id(&node_id)?,
        })
    }

    /// Moves a node one place down.
    pub fn move_down(&self, node_id: String) -> Result<ChangeView, BridgeError> {
        self.apply(Intent::MoveDown {
            node: parse_id(&node_id)?,
        })
    }

    /// Reverts the last undo step.
    pub fn undo(&self) -> Result<ChangeView, BridgeError> {
        Ok(self.lock()?.undo()?.into())
    }

    /// The labels of the step undo would revert and the step redo would reapply, for the title
    /// bar after something other than an intent of this call changed the document (an agent).
    pub fn history_labels(&self) -> Result<HistoryLabelsView, BridgeError> {
        let session = self.lock()?;
        Ok(HistoryLabelsView {
            undo_label: session.undo_label().map(str::to_owned),
            redo_label: session.redo_label().map(str::to_owned),
        })
    }

    /// Reapplies the last undone step.
    pub fn redo(&self) -> Result<ChangeView, BridgeError> {
        Ok(self.lock()?.redo()?.into())
    }

    /// Saves when the autosave policy says so. The app calls it about every 100 ms.
    pub fn flush_if_due(&self) -> Result<FlushOutcome, BridgeError> {
        Ok(self.lock()?.flush_if_due(SystemClock.now()).into())
    }

    /// Saves now whatever the autosave timing says: the app calls it before it leaves the
    /// resume. Does nothing when nothing is unsaved.
    pub fn save_now(&self) -> Result<FlushOutcome, BridgeError> {
        Ok(self.lock()?.save_now(SystemClock.now()).into())
    }

    /// The save status as the status bar shows it.
    pub fn save_status(&self) -> Result<SaveStatusView, BridgeError> {
        Ok(self.lock()?.save_status(SystemClock.now()).into())
    }
}

fn text_target(own: bool) -> TextTarget {
    if own {
        TextTarget::OwnToVersion
    } else {
        TextTarget::Shared
    }
}

#[cfg(test)]
mod tests {
    use super::super::error::BridgeErrorKind;
    use rg_model::{FieldKind, NodeId};

    use super::super::inspector::{AccentView, PageSizeView};
    use super::super::library::Library;
    use super::super::views::SaveState;
    use super::*;

    struct Fixture {
        folder: tempfile::TempDir,
        library: Library,
        session: ResumeSession,
    }

    fn fixture() -> Fixture {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = Library::open(folder.path().display().to_string()).expect("opens");
        let id = library
            .workspace
            .create_from_draft(rg_model::fixtures::alex_morgan())
            .expect("the sample is valid");
        let session = library.open_session(id.to_string()).expect("opens");
        Fixture {
            folder,
            library,
            session,
        }
    }

    fn section_ids(session: &ResumeSession) -> Vec<String> {
        session
            .outline()
            .expect("outline")
            .sections
            .into_iter()
            .map(|row| row.id)
            .collect()
    }

    #[test]
    fn the_page_is_scene_json_the_painter_can_read() {
        let page = fixture().session.page().expect("page");
        let scene: serde_json::Value = serde_json::from_str(&page.scene_json).expect("JSON");
        assert_eq!(
            scene["pages"].as_array().map(Vec::len),
            Some(page.pages as usize)
        );
        assert!(page.words > 0);
        assert!(page.scene_json.contains("Alex Morgan"));
    }

    #[test]
    fn the_status_bar_and_the_check_agree_on_the_score() {
        let fixture = fixture();
        let bar = fixture.session.status_bar().expect("status bar");
        let check = fixture.session.check_summary().expect("check");
        assert_eq!(bar.screening_score, check.score);
        assert_eq!(bar.save.state, SaveState::Saved);
        assert!(bar.pages >= 1);
    }

    #[test]
    fn the_history_labels_follow_undo_and_redo() {
        let fixture = fixture();
        let none = fixture.session.history_labels().expect("reads");
        assert_eq!((none.undo_label, none.redo_label), (None, None));
        let before = section_ids(&fixture.session);
        fixture.session.move_down(before[0].clone()).expect("moves");
        let moved = fixture.session.history_labels().expect("reads");
        assert_eq!(moved.undo_label.as_deref(), Some("Move section"));
        assert_eq!(moved.redo_label, None);
        fixture.session.undo().expect("undoes");
        let undone = fixture.session.history_labels().expect("reads");
        assert_eq!(undone.undo_label, None);
        assert_eq!(undone.redo_label.as_deref(), Some("Move section"));
    }

    #[test]
    fn moving_a_section_down_is_undone_and_redone_with_its_label() {
        let fixture = fixture();
        let before = section_ids(&fixture.session);
        let moved = fixture.session.move_down(before[0].clone()).expect("moves");
        assert!(moved.document_changed);
        assert_eq!(moved.undo_label.as_deref(), Some("Move section"));
        assert_ne!(section_ids(&fixture.session), before);

        let undone = fixture.session.undo().expect("undoes");
        assert_eq!(undone.redo_label.as_deref(), Some("Move section"));
        assert_eq!(section_ids(&fixture.session), before);

        fixture.session.redo().expect("redoes");
        assert_ne!(section_ids(&fixture.session), before);
    }

    #[test]
    fn hiding_a_section_marks_it_hidden_in_the_outline() {
        let fixture = fixture();
        let id = section_ids(&fixture.session)[0].clone();
        fixture
            .session
            .set_included(id.clone(), false)
            .expect("hides");
        let outline = fixture.session.outline().expect("outline");
        assert!(
            outline
                .sections
                .iter()
                .any(|row| row.id == id && row.hidden)
        );
    }

    #[test]
    fn shared_text_reaches_the_page_and_is_saved_by_the_timer() {
        let fixture = fixture();
        let field = FieldRef::new(NodeId::header(), FieldKind::Name).to_string();
        let change = fixture
            .session
            .set_text(field, "Alexandra Morgan".to_owned(), false)
            .expect("sets the name");
        assert!(change.document_changed);
        assert!(
            fixture
                .session
                .page()
                .expect("page")
                .scene_json
                .contains("Alexandra")
        );
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert_eq!(
            fixture.session.flush_if_due().expect("flushes"),
            FlushOutcome::Saved
        );
        assert_eq!(
            fixture.session.save_status().expect("status").state,
            SaveState::Saved
        );
        assert_eq!(
            fixture.session.flush_if_due().expect("flushes"),
            FlushOutcome::NotDue
        );
    }

    #[test]
    fn saving_now_does_not_wait_for_the_timer() {
        let fixture = fixture();
        assert_eq!(
            fixture.session.save_now().expect("saves"),
            FlushOutcome::NotDue
        );
        let field = FieldRef::new(NodeId::header(), FieldKind::Name).to_string();
        fixture
            .session
            .set_text(field, "Alexandra Morgan".to_owned(), false)
            .expect("sets the name");
        assert_eq!(
            fixture.session.save_now().expect("saves"),
            FlushOutcome::Saved
        );
        assert_eq!(
            fixture.session.save_status().expect("status").state,
            SaveState::Saved
        );
    }

    #[test]
    fn selecting_another_version_changes_the_open_row() {
        let fixture = fixture();
        let versions = fixture.session.outline().expect("outline").versions;
        let other = versions.iter().find(|row| !row.open).expect("two versions");
        let change = fixture
            .session
            .select_version(other.id.clone())
            .expect("selects");
        assert!(change.selection_changed);
        let open: Vec<String> = fixture
            .session
            .outline()
            .expect("outline")
            .versions
            .into_iter()
            .filter(|row| row.open)
            .map(|row| row.id)
            .collect();
        assert_eq!(open, vec![other.id.clone()]);
    }

    #[test]
    fn a_design_change_changes_the_page_and_is_read_back() {
        let fixture = fixture();
        let before = fixture.session.page().expect("page");
        let design = fixture.session.design().expect("design");
        assert_eq!(design.page, PageSizeView::A4);
        let change = fixture
            .session
            .set_design(DesignPatchView {
                page: Some(PageSizeView::UsLetter),
                theme_id: Some("classic".to_owned()),
                accent: Some(AccentView::Teal),
                ..DesignPatchView::default()
            })
            .expect("changes the design");
        assert!(change.document_changed);
        assert_eq!(change.undo_label.as_deref(), Some("Change design"));
        let after = fixture.session.design().expect("design");
        assert_eq!(after.page, PageSizeView::UsLetter);
        assert_eq!(after.theme_id.as_deref(), Some("classic"));
        assert_eq!(after.accent, AccentView::Teal);
        assert_ne!(
            before.scene_json,
            fixture.session.page().expect("page").scene_json
        );
    }

    #[test]
    fn the_languages_of_the_resume_are_listed_with_the_open_one() {
        let fixture = fixture();
        let languages = fixture.session.languages().expect("languages");
        assert_eq!(languages.current, languages.primary);
        assert!(languages.all.contains(&languages.primary));
    }

    #[test]
    fn the_included_tree_follows_the_eye_of_a_section() {
        let fixture = fixture();
        let before = fixture.session.included_tree().expect("tree");
        assert!(before.total > 0 && before.shown <= before.total);
        let id = before
            .nodes
            .iter()
            .find(|node| node.depth == 0 && node.ticked)
            .expect("a section the version shows")
            .id
            .clone();
        fixture
            .session
            .set_included(id.clone(), false)
            .expect("hides");
        let after = fixture.session.included_tree().expect("tree");
        assert!(after.shown < before.shown);
        let row = after.nodes.iter().find(|node| node.id == id).expect("row");
        assert!(!row.ticked && row.depth == 0);
    }

    #[test]
    fn a_job_post_is_stored_and_matched_against_the_version() {
        let fixture = fixture();
        assert_eq!(fixture.session.job_text().expect("job"), "");
        assert_eq!(fixture.session.keyword_match().expect("match"), None);
        let change = fixture
            .session
            .set_job_text("Data Engineer. You will use Python, Spark and Kafka.".to_owned())
            .expect("sets the job");
        assert!(change.document_changed);
        assert!(fixture.session.job_text().expect("job").contains("Kafka"));
        let found = fixture
            .session
            .keyword_match()
            .expect("match")
            .expect("a match for a job post");
        assert!(found.total >= found.matched && found.total > 0);
    }

    #[test]
    fn the_check_report_lists_findings_with_the_score_of_the_status_bar() {
        let fixture = fixture();
        let report = fixture.session.check_report().expect("check");
        let bar = fixture.session.status_bar().expect("status");
        assert_eq!(report.score, bar.screening_score);
        assert!(report.ready && report.errors.is_empty());
        assert!(report.passes.len() > 1);
    }

    #[test]
    fn a_pdf_is_written_into_thefolder_under_the_template_name() {
        let fixture = fixture();
        let exports = fixture.folder.path().join("exports");
        let exported = fixture
            .session
            .export_pdf(exports.display().to_string())
            .expect("exports");
        assert!(
            Path::new(&exported.file_name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
        );
        let bytes = std::fs::read(&exported.path).expect("the file exists");
        assert!(bytes.starts_with(b"%PDF"));
    }

    #[test]
    fn a_pdf_is_refused_while_the_check_has_errors() {
        let fixture = fixture();
        let field = FieldRef::new(NodeId::header(), FieldKind::Name).to_string();
        fixture
            .session
            .set_text(field, String::new(), false)
            .expect("clears the name");
        let exports = fixture.folder.path().join("exports");
        let refused = fixture.session.export_pdf(exports.display().to_string());
        assert!(matches!(
            refused,
            Err(BridgeError {
                kind: BridgeErrorKind::NotReady,
                ..
            })
        ));
        assert!(!exports.exists());
    }

    /// The field of the first bullet of the first entry the page shows, with its text.
    fn first_bullet(fixture: &Fixture) -> (String, String) {
        let scene: serde_json::Value =
            serde_json::from_str(&fixture.session.page().expect("page").scene_json).expect("JSON");
        scene["pages"][0]["items"]
            .as_array()
            .expect("items")
            .iter()
            .find_map(|item| {
                let field = item["source"]["target"]["field"].as_str()?;
                field.ends_with(".bullet").then(|| {
                    (
                        field.to_owned(),
                        item["text"].as_str().unwrap_or_default().to_owned(),
                    )
                })
            })
            .expect("a bullet run")
    }

    #[test]
    fn a_hit_on_a_bullet_gives_the_caret_and_selection_rectangles_of_the_same_text() {
        let fixture = fixture();
        let (field, _) = first_bullet(&fixture);
        let target = TextTargetView {
            reference: field.clone(),
            value: None,
        };
        let caret = fixture
            .session
            .caret_rect(target.clone(), 3)
            .expect("caret")
            .expect("a rectangle");
        let hit = fixture
            .session
            .hit_test(
                caret.page,
                caret.rect.x + 0.1,
                caret.rect.y + caret.rect.height / 2.0,
            )
            .expect("hit")
            .expect("on text");
        assert_eq!(hit.target, target);
        assert_eq!(hit.offset, 3);
        let rects = fixture
            .session
            .selection_rects(target, 0, 3)
            .expect("selection");
        assert_eq!(rects.len(), 1);
        assert!((rects[0].rect.x + rects[0].rect.width - caret.rect.x).abs() < 0.01);
        assert!(
            fixture
                .session
                .hit_test(0, -5.0, -5.0)
                .expect("hit")
                .is_none()
        );
        let beside = fixture
            .session
            .hit_test(caret.page, 5.0, caret.rect.y + caret.rect.height / 2.0)
            .expect("hit")
            .expect("on the line");
        assert_eq!(beside.target.reference, field);
        assert_eq!(beside.offset, 0);
    }

    #[test]
    fn an_editable_field_reads_the_text_the_page_shows() {
        let fixture = fixture();
        let (field, text) = first_bullet(&fixture);
        let view = fixture
            .session
            .editable_field(field)
            .expect("reads")
            .expect("shown");
        assert!(text.starts_with(&view.text[..view.text.len().min(10)]));
        assert!(!view.own && !view.multiline);
        assert!(view.next_bullet.is_some() || view.previous_bullet.is_some());
        let unknown = fixture
            .session
            .editable_field("bullet9999.bullet".to_owned());
        assert!(unknown.is_err() || unknown.expect("reads").is_none());
    }

    #[test]
    fn return_paste_and_remove_change_the_bullets_and_undo_each_in_one_step() {
        let fixture = fixture();
        let (field, _) = first_bullet(&fixture);
        let bullet = field.trim_end_matches(".bullet").to_owned();
        let inserted = fixture
            .session
            .insert_bullet(bullet.clone(), BulletPlacementView::After, String::new())
            .expect("inserts");
        assert_eq!(inserted.created.len(), 1);
        assert_eq!(inserted.undo_label.as_deref(), Some("Add bullet"));
        let created = inserted.created[0].clone();

        let pasted = fixture
            .session
            .paste_into_bullet(
                created.clone(),
                String::new(),
                "a\nb".to_owned(),
                String::new(),
                false,
            )
            .expect("pastes");
        assert_eq!(pasted.created.len(), 1);
        assert_eq!(pasted.undo_label.as_deref(), Some("Paste lines"));

        let split = fixture
            .session
            .split_bullet(created.clone(), "x".to_owned(), "y".to_owned(), false)
            .expect("splits");
        assert_eq!(split.created.len(), 1);

        let removed = fixture.session.remove_node(created).expect("removes");
        assert_eq!(removed.undo_label.as_deref(), Some("Delete bullet"));
        fixture.session.undo().expect("undoes the removal");
        fixture.session.undo().expect("undoes the split");
        let undone = fixture.session.undo().expect("undoes the paste");
        assert_eq!(undone.redo_label.as_deref(), Some("Paste lines"));
    }

    #[test]
    fn an_empty_field_that_is_being_edited_has_a_caret_rectangle() {
        let fixture = fixture();
        let (field, _) = first_bullet(&fixture);
        fixture
            .session
            .set_text(field.clone(), String::new(), false)
            .expect("clears the bullet");
        let target = TextTargetView {
            reference: field.clone(),
            value: None,
        };
        assert!(
            fixture
                .session
                .caret_rect(target.clone(), 0)
                .expect("caret")
                .is_none()
        );
        fixture
            .session
            .set_editing_field(Some(field))
            .expect("marks the field");
        assert!(
            fixture
                .session
                .caret_rect(target.clone(), 0)
                .expect("caret")
                .is_some()
        );
        fixture.session.set_editing_field(None).expect("stops");
        assert!(
            fixture
                .session
                .caret_rect(target, 0)
                .expect("caret")
                .is_none()
        );
    }

    #[test]
    fn a_malformed_field_reference_is_an_invalid_argument() {
        let fixture = fixture();
        let result = fixture
            .session
            .set_text("no dot here".to_owned(), String::new(), false);
        assert!(matches!(
            result,
            Err(BridgeError {
                kind: BridgeErrorKind::InvalidArgument,
                ..
            })
        ));
        drop(fixture.library);
    }
}
