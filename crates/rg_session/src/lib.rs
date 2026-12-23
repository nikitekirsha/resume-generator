//! The application layer between the domain crates and the interface.
//!
//! The interface reads views from this crate and sends it intents; it has no UI code and no
//! clock of its own, so everything here is testable with plain Rust and a test clock.
//!
//! - [`Workspace`] is the data folder: the library of resumes with screening scores, creating,
//!   duplicating, renaming, the trash, storage numbers, the example resumes of a new library, and
//!   opening a [`Session`].
//! - [`Session`] is one open resume. It owns the document, the undo [`History`](rg_model::History),
//!   the open version and language, the autosave state and the derived views. Edits arrive as
//!   [`Intent`]s; each is one undo step with a label and returns a [`Change`].
//! - Autosave is a state machine driven by the caller's clock ([`Session::flush_if_due`]):
//!   a save is due 300 ms after the last change or one second after the first unsaved one.
//!   [`SaveStatus`] is what the status bar shows.
//! - Derived views ([`Session::page`], [`Session::check`], [`Session::outline`], and so on) are
//!   computed lazily and cached per document revision, version and language.
//! - Exports ([`Session::export_pdf`], [`Session::export_all_zip`], [`Session::plain_text`],
//!   [`Session::export_json`]) keep a "Before an export" snapshot in the history first.
//! - The photo ([`Session::set_photo`], [`Session::remove_photo`],
//!   [`Session::set_photo_visible`], [`Session::photo`]) is a file in the resume's asset folder;
//!   pages, thumbnails and PDFs get its picture with the scene ([`Session::page_images`]).

mod agent_access;
mod agent_design;
mod agent_names;
mod autosave;
mod blocks;
mod bullets;
mod change;
mod change_words;
mod contacts;
mod dates;
mod design;
mod diff;
mod edit;
mod editing;
mod error;
mod examples;
mod export;
mod findings;
mod form;
mod history_list;
mod ids;
mod import_review;
mod intent;
mod job_actions;
mod kept_states;
mod languages;
mod library_card;
mod library_exports;
mod library_state;
mod library_trash;
mod library_view;
mod names;
mod navigation;
mod own_text;
mod pending;
mod photo;
mod pickers;
mod pipeline;
mod proposal;
mod proposals;
mod restore;
mod save;
mod section_form;
mod session;
mod settings;
mod settings_text;
mod states;
mod storage;
mod theme_file;
mod thumbnail;
mod time;
mod tree;
mod versions;
mod view_cache;
mod views;
mod workspace;

pub use agent_access::{PAGE_PICTURE_WIDTHS, PagePicture, SharedSession};
pub use agent_design::{
    AccentOption, CustomizeOptions, DesignOptions, DesignState, FontOption, NamedOption,
    RangeOption, ThemeOption, design_options, design_state,
};
pub use agent_names::agent_name;
pub use autosave::{DiskCopy, IDLE_DELAY_MS, MAX_DELAY_MS, SaveStatus};
pub use blocks::{BlockKind, DropPlace, PageBlock, PageBlocks};
pub use bullets::pastes_as_bullets;
pub use change::Change;
pub use contacts::{ContactInput, ContactKind, country_of_language};
pub use dates::{
    DateProblem, dates_text, month_name, read_date, read_dates, short_month_name, year_choices,
};
pub use design::{
    Customization, DesignChange, DesignRow, DesignSetting, SettingChange, ThemeChoice,
    built_in_themes, contacts_name, entries_name, font_families, header_name, heading_name,
    links_name, part_color_name, part_name,
};
pub use diff::DiffSummary;
pub use editing::{BulletEnd, EditableField};
pub use error::{Result, SessionError};
pub use export::{ExportOptions, ExportedFile};
pub use findings::FindingStep;
pub use form::{FillForm, FormField, FormFields, form_fields};
pub use history_list::{HistoryDay, HistoryState, history_days, snapshot_title};
pub use import_review::recognition_summary;
pub use intent::{
    BulletPlacement, ContactValue, DateField, DesignPatch, Intent, NewContact, NewContent,
    TextTarget, VersionStart,
};
pub use kept_states::AUTOSAVED_EVERY_MS;
pub use languages::{LanguageStatus, UntranslatedText};
pub use library_card::{CardAction, edited_when, source_name};
pub use library_exports::EXPORTS_FOLDER;
pub use library_trash::TrashListing;
pub use library_view::{LibraryCounts, LibraryFilter, LibraryView, RECENT_DAYS};
pub use names::{DEFAULT_FILE_NAME_TEMPLATE, sanitize as sanitize_file_name};
pub use navigation::drop_before;
pub use own_text::OwnTextMark;
pub use pending::{
    IMPORT_EXTENSIONS, PendingImport, PendingItem, PendingListing, review_summary, untitled_import,
};
pub use photo::{ChosenPhoto, PHOTO_EXTENSIONS, PhotoView};
pub use pickers::{FieldPicker, SectionInfo, SectionLook, Tag, TagKind, TagLine, TagSuggestion};
pub use pipeline::base_theme;
pub use proposal::{ChangeAction, ChangeKind, EntryFields, PlannedChange, ProposedChange};
pub use proposals::{
    Applied, ChangeMark, ChangeReview, ChangeStatus, CreatedNode, Decision, Mark, MarkRect,
    Placement, ProposalEvent, ProposalListener, ProposalPage, ProposalRequest, ProposalReview,
    ProposalStatus, ProposalSummary, ReviewOutcome, Submission, Subscription,
};
pub use rg_check::{
    CheckReport, Finding, KeywordHit, KeywordMatch, MissingContact, Rule, Target, language_name,
};
pub use rg_import::{
    Doubt, DoubtId, DoubtKind, DoubtTarget, ImportDraft, ImportError, ImportProgress, ImportSource,
    ImportStep, Resolution, ReviewItem, ReviewSection, ReviewStatus, SkillGrouping,
};
pub use rg_store::{
    BackupRestore, Clock, MoveOutcome, RestoredResume, SnapshotId, SnapshotInfo, SnapshotReason,
    SystemClock,
};
/// The Customize panel's choices and the accent swatches, as the theme crate defines them.
pub use rg_theme::{
    Accent as AccentSwatch, BulletGlyph, ContactSeparator, ContactsLayout, ENTRY_GAP_RANGE,
    EntryPart, EntryParts, EntryStyle, HEADING_SIZE_RANGE, HeaderAlign, HeadingChoice,
    LINE_HEIGHT_RANGE, LinkDisplay, NAME_SIZE_RANGE, PART_GAP_RANGE, PartColor, PartStyle,
    SECTION_GAP_RANGE, SIDE_MARGIN_RANGE, SectionOverrides, TEXT_SIZE_RANGE, TOP_MARGIN_RANGE,
    ThemeCustomization,
};
pub use save::Flush;
pub use section_form::SectionForm;
pub use session::Session;
pub use settings::{
    AgentMode, AgentSettings, BackupFrequency, DEFAULT_KEEP_BACKUPS, DEFAULT_THEME_ID,
    EditingSettings, ExportSettings, GeneralSettings, ImportSettings, KEEP_BACKUP_CHOICES,
    KeyboardSettings, LoadedSettings, NamedRegion, SETTINGS_VERSION, Settings, StorageSettings,
    UpdateSettings, paper_size_for_region, phone_region_choices, region_of_locale,
};
pub use settings_text::{
    byte_size, checked_when, last_backup_when, restore_summary, storage_summary,
};
pub use states::StatePreview;
pub use storage::{BackupReport, StorageHold, backup_due};
pub use views::{
    ComputeCounts, ContactRow, ContactsRow, EntryRow, IncludedNode, IncludedTree, Outline,
    ScoreBand, SectionRow, StatusBar, Untranslated, VersionRow,
};
pub use workspace::{CleanUp, LibraryItem, ResumeListing, VersionListing, Workspace};
