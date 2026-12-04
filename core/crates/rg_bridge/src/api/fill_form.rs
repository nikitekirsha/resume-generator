//! The Fill a form window: a resume read without an editing session, so that the second process
//! that shows the window cannot write the file.

use std::sync::{Arc, Mutex, MutexGuard};

use rg_model::LangTag;
use rg_session::{FillForm, FormField, FormFields, Workspace};

use super::error::BridgeError;
use super::library::Library;
use super::views::parse_id;

/// One row of the form: what forms call it, what the row shows and what a click copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormFieldView {
    /// "First name".
    pub label: String,
    /// The text of the row; "3 bullets, as plain lines" for a description.
    pub display: String,
    /// What a click copies; the lines of a description are separated by line breaks.
    pub value: String,
}

impl From<FormField> for FormFieldView {
    fn from(field: FormField) -> Self {
        Self {
            label: field.label,
            display: field.display,
            value: field.value,
        }
    }
}

/// Every field of one version in one language, in the order forms ask for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormFieldsView {
    /// Name, contacts and links.
    pub contact: Vec<FormFieldView>,
    /// One list of fields per job.
    pub jobs: Vec<Vec<FormFieldView>>,
    /// One list of fields per school.
    pub schools: Vec<Vec<FormFieldView>>,
    /// All of it as plain text, for "Copy all as text".
    pub text: String,
}

impl From<FormFields> for FormFieldsView {
    fn from(fields: FormFields) -> Self {
        let convert = |rows: Vec<FormField>| rows.into_iter().map(FormFieldView::from).collect();
        Self {
            text: fields.text(),
            contact: convert(fields.contact),
            jobs: fields.jobs.into_iter().map(convert).collect(),
            schools: fields.schools.into_iter().map(convert).collect(),
        }
    }
}

/// A version the window can list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormVersionView {
    /// The version's id.
    pub id: String,
    /// Its name.
    pub name: String,
}

/// A resume as the Fill a form window reads it.
#[flutter_rust_bridge::frb(opaque)]
pub struct FillFormSource {
    workspace: Arc<Workspace>,
    form: Mutex<FillForm>,
    id: rg_model::NodeId,
}

impl FillFormSource {
    fn lock(&self) -> Result<MutexGuard<'_, FillForm>, BridgeError> {
        self.form
            .lock()
            .map_err(|_| BridgeError::session_poisoned())
    }

    /// The title of the resume.
    pub fn name(&self) -> Result<String, BridgeError> {
        Ok(self.lock()?.name().to_owned())
    }

    /// The versions in the order of the outline.
    pub fn versions(&self) -> Result<Vec<FormVersionView>, BridgeError> {
        Ok(self
            .lock()?
            .versions()
            .iter()
            .map(|version| FormVersionView {
                id: version.id.to_string(),
                name: version.name.clone(),
            })
            .collect())
    }

    /// The fields of `version` (the first one when `None`) in `language` (the resume's main
    /// language when `None`).
    pub fn fields(
        &self,
        version: Option<String>,
        language: Option<String>,
    ) -> Result<FormFieldsView, BridgeError> {
        let version = version.as_deref().map(parse_id).transpose()?;
        let language = language
            .as_deref()
            .map(LangTag::parse)
            .transpose()
            .map_err(BridgeError::from)?;
        Ok(self
            .lock()?
            .fields(version.as_ref(), language.as_ref())?
            .into())
    }

    /// Reads the resume again when the file changed since it was read; says whether it did.
    pub fn reload_if_changed(&self) -> Result<bool, BridgeError> {
        let mut form = self.lock()?;
        if self.workspace.fill_form_is_current(&form)? {
            return Ok(false);
        }
        *form = self.workspace.fill_form(&self.id)?;
        Ok(true)
    }
}

impl Library {
    /// Reads a resume for the Fill a form window. Nothing is written and the resume is not
    /// marked as opened.
    pub fn open_fill_form(&self, resume_id: String) -> Result<FillFormSource, BridgeError> {
        let id = parse_id(&resume_id)?;
        let form = self.workspace.fill_form(&id)?;
        Ok(FillFormSource {
            workspace: Arc::clone(&self.workspace),
            form: Mutex::new(form),
            id,
        })
    }
}

#[cfg(test)]
mod tests {
    use rg_model::fixtures::alex_morgan;

    use super::*;

    fn library_with_sample() -> (tempfile::TempDir, Library, String) {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let library = Library::open(folder.path().display().to_string()).expect("opens");
        let id = library
            .workspace
            .create_from_draft(alex_morgan())
            .expect("the sample is valid")
            .to_string();
        (folder, library, id)
    }

    #[test]
    fn the_source_lists_versions_and_the_fields_of_one() {
        let (_folder, library, id) = library_with_sample();
        let source = library.open_fill_form(id).expect("opens");
        let versions = source.versions().expect("versions");
        assert_eq!(versions[0].name, "Senior");
        let fields = source
            .fields(Some(versions[0].id.clone()), Some("de".to_owned()))
            .expect("fields");
        assert_eq!(fields.contact[0].value, "Alex");
        assert!(fields.text.starts_with("Contact\nFirst name: Alex"));
    }

    #[test]
    fn a_language_the_resume_lacks_is_refused() {
        let (_folder, library, id) = library_with_sample();
        let source = library.open_fill_form(id).expect("opens");
        assert!(source.fields(None, Some("fr".to_owned())).is_err());
    }

    #[test]
    fn the_source_reloads_only_after_the_file_changed() {
        let (_folder, library, id) = library_with_sample();
        let source = library.open_fill_form(id.clone()).expect("opens");
        assert!(!source.reload_if_changed().expect("checks"));

        let session = library.open_session(id).expect("opens");
        session
            .set_text(
                "header.name".to_owned(),
                "Alexandra Morgan".to_owned(),
                false,
            )
            .expect("edits");
        session.save_now().expect("saves");

        assert!(source.reload_if_changed().expect("checks"));
        let fields = source.fields(None, None).expect("fields");
        assert_eq!(fields.contact[0].value, "Alexandra");
        assert!(!source.reload_if_changed().expect("checks"));
    }

    #[test]
    fn a_bad_id_is_an_invalid_argument() {
        let (_folder, library, _) = library_with_sample();
        assert!(library.open_fill_form("not an id!".to_owned()).is_err());
    }
}
