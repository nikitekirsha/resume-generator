//! Exporting: PDF, every version in every language as a ZIP, plain text, a JSON copy.
//!
//! Each export first keeps the current state in the history ("Before an export", "PDF, Senior").
//! A PDF is refused while the screening check has errors; the check is the same one the
//! inspector shows.

use rg_i18n::{trf, trn};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use rg_export::{PdfOptions, pdf, plain_text};
use rg_model::{LangTag, NodeId, Resume};
use rg_store::SnapshotReason;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

use crate::error::{Result, SessionError};
use crate::names::{
    DEFAULT_FILE_NAME_TEMPLATE, NameValues, UniqueNames, expand, sanitize, with_extension,
};
use crate::pipeline::{EditorAids, check_version, layout_version};
use crate::session::Session;
use crate::time::iso_date;

/// How a PDF is written and named; the "Export defaults" of Settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportOptions {
    /// Make links clickable. The address is always printed as text too.
    pub clickable_links: bool,
    /// Embed structured data (metadata and the accessibility declaration) for screening tools.
    pub embed_structured_data: bool,
    /// The file name template; `{name}`, `{version}`, `{language}` and `{date}` are filled in.
    pub file_name_template: String,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            clickable_links: true,
            embed_structured_data: true,
            file_name_template: DEFAULT_FILE_NAME_TEMPLATE.to_owned(),
        }
    }
}

impl ExportOptions {
    pub(crate) fn pdf_options(&self) -> PdfOptions {
        PdfOptions {
            clickable_links: self.clickable_links,
            embed_structured_data: self.embed_structured_data,
        }
    }
}

/// An exported file: a name to offer in the save dialog and the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedFile {
    /// A safe file name.
    pub file_name: String,
    /// The content.
    pub bytes: Vec<u8>,
}

/// A version in a language: one PDF of the ZIP.
struct Target {
    version: NodeId,
    version_name: String,
    lang: LangTag,
}

impl Session {
    /// The languages "Export all versions" writes: the exported ones, or the main language when
    /// none is marked.
    fn exported_languages(&self) -> Vec<LangTag> {
        let marked: Vec<LangTag> = self
            .resume
            .languages
            .all()
            .filter(|lang| self.resume.languages.exported.contains(lang))
            .cloned()
            .collect();
        if marked.is_empty() {
            vec![self.resume.languages.primary.clone()]
        } else {
            marked
        }
    }

    /// How PDFs are written and named according to the settings of the workspace: the template,
    /// structured data and clickable links.
    pub fn export_options(&self) -> ExportOptions {
        self.shared
            .settings
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .export_options()
    }

    /// The name a person sees in the save dialog for the PDF of the open version.
    pub fn pdf_file_name(&self, options: &ExportOptions) -> String {
        let version = self.resume.version(&self.version).map(|v| v.name.as_str());
        file_name(
            &self.resume,
            options,
            version.unwrap_or_default(),
            &self.lang,
            &iso_date(self.shared.clock.now()),
        )
    }

    fn snapshot_before_export(&self, detail: String) -> Result<()> {
        self.shared
            .store
            .snapshot(&self.resume, SnapshotReason::BeforeExport, Some(detail))?;
        Ok(())
    }

    fn open_version_name(&self) -> String {
        self.resume
            .version(&self.version)
            .map(|v| v.name.clone())
            .unwrap_or_default()
    }

    /// The PDF of the open version in the open language. Fails with
    /// [`SessionError::NotReady`] while the check has errors.
    pub fn export_pdf(&mut self, options: &ExportOptions) -> Result<ExportedFile> {
        let errors = self
            .check()
            .errors
            .iter()
            .map(|f| f.title.clone())
            .collect::<Vec<_>>();
        if !errors.is_empty() {
            return Err(SessionError::NotReady(errors));
        }
        self.snapshot_before_export(trf(
            "PDF, {version}",
            &[("version", &self.open_version_name())],
        ))?;
        let file_name = self.pdf_file_name(options);
        let bytes = pdf(&self.exported_page().document, &options.pdf_options())?;
        Ok(ExportedFile { file_name, bytes })
    }

    /// Writes the PDF of the open version to `path`.
    pub fn export_pdf_to(&mut self, path: &Path, options: &ExportOptions) -> Result<()> {
        let file = self.export_pdf(options)?;
        write_file(path, &file.bytes)
    }

    /// Every version in every exported language, one PDF each, in one ZIP. File names follow the
    /// template; names that repeat get a counter. Nothing is written if any of them has check
    /// errors.
    pub fn export_all_zip(&mut self, options: &ExportOptions) -> Result<ExportedFile> {
        let targets: Vec<Target> = self
            .resume
            .versions
            .iter()
            .flat_map(|version| {
                self.exported_languages().into_iter().map(|lang| Target {
                    version: version.id.clone(),
                    version_name: version.name.clone(),
                    lang,
                })
            })
            .collect();
        let now = self.shared.clock.now();
        let date = iso_date(now);
        let mut pdfs = Vec::new();
        let mut errors = Vec::new();
        for target in &targets {
            let layout = layout_version(
                &self.shared.layouter,
                &self.resume,
                &target.version,
                &target.lang,
                &EditorAids::default(),
            );
            self.counts.layouts += 1;
            let report = check_version(
                &self.resume,
                &target.version,
                &target.lang,
                now,
                &layout.report,
            );
            self.counts.checks += 1;
            errors.extend(
                report
                    .errors
                    .iter()
                    .map(|f| format!("{} ({}): {}", target.version_name, target.lang, f.title)),
            );
            if errors.is_empty() {
                let bytes = pdf(&layout.document, &options.pdf_options())?;
                pdfs.push((
                    file_name(
                        &self.resume,
                        options,
                        &target.version_name,
                        &target.lang,
                        &date,
                    ),
                    bytes,
                ));
            }
        }
        if !errors.is_empty() {
            return Err(SessionError::NotReady(errors));
        }
        self.snapshot_before_export(trn(
            pdfs.len() as u64,
            "ZIP, {count} PDF",
            "ZIP, {count} PDFs",
            &[],
        ))?;
        let bytes = zip_files(pdfs)?;
        Ok(ExportedFile {
            file_name: sanitize(&format!("{} - all versions.zip", self.resume.name)),
            bytes,
        })
    }

    /// The plain text of the open version in reading order: what a parser receives from the PDF.
    pub fn plain_text(&mut self) -> String {
        plain_text(&self.exported_page().document)
    }

    /// The plain text as a file; kept in the history like any export.
    pub fn export_text(&mut self, options: &ExportOptions) -> Result<ExportedFile> {
        self.snapshot_before_export(trf(
            "Text, {version}",
            &[("version", &self.open_version_name())],
        ))?;
        let file_name = with_extension(&self.pdf_file_name(options), "txt");
        Ok(ExportedFile {
            file_name,
            bytes: self.plain_text().into_bytes(),
        })
    }

    /// A JSON copy of the whole resume, with every version and language, as it is now.
    pub fn export_json(&self) -> Result<ExportedFile> {
        self.snapshot_before_export("JSON".to_owned())?;
        let mut json = self.resume.to_json_pretty()?;
        json.push('\n');
        Ok(ExportedFile {
            file_name: self.json_file_name(),
            bytes: json.into_bytes(),
        })
    }

    /// The name [`Session::export_json`] gives the file.
    pub fn json_file_name(&self) -> String {
        sanitize(&format!("{}.json", self.resume.name))
    }

    /// Writes the JSON copy to `path`.
    pub fn export_json_to(&self, path: &Path) -> Result<()> {
        let file = self.export_json()?;
        write_file(path, &file.bytes)
    }
}

/// The file name of one PDF: the template filled in with the person's name in `lang`.
pub(crate) fn file_name(
    resume: &Resume,
    options: &ExportOptions,
    version: &str,
    lang: &LangTag,
    date: &str,
) -> String {
    let (person, _) = resume
        .header
        .name
        .get_or_fallback(lang, &resume.languages.primary);
    let person = if person.is_empty() {
        resume.name.as_str()
    } else {
        person
    };
    expand(
        &options.file_name_template,
        &NameValues {
            name: person,
            version,
            language: lang.as_str(),
            date,
        },
    )
}

fn zip_files(files: Vec<(String, Vec<u8>)>) -> Result<Vec<u8>> {
    let zip_error = |error: &dyn std::fmt::Display| SessionError::Zip(error.to_string());
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut names = UniqueNames::default();
    for (name, bytes) in files {
        writer
            .start_file(names.claim(&name), options)
            .map_err(|e| zip_error(&e))?;
        writer.write_all(&bytes).map_err(|e| zip_error(&e))?;
    }
    let cursor = writer.finish().map_err(|e| zip_error(&e))?;
    Ok(cursor.into_inner())
}

pub(crate) fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let io = |source| SessionError::Io {
        path: PathBuf::from(path),
        source,
    };
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    std::fs::write(path, bytes).map_err(io)
}
