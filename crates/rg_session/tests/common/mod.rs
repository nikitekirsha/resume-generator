//! Shared setup of the session tests: a temp data folder, a clock that moves by hand and the
//! sample resume.

#![allow(dead_code)] // each test file uses a part of this

use jiff::{SignedDuration, Timestamp};
use rg_model::fixtures::alex_morgan;
use rg_model::{Entry, LangTag, NodeId, Resume, SectionBody, SectionKind, SeededIds};
use rg_session::{Session, Workspace};
use rg_store::TestClock;
use tempfile::TempDir;

/// The start of every test: 2026-11-21 12:00:00 UTC.
pub const START: &str = "2026-11-21T12:00:00Z";

pub struct Env {
    pub dir: TempDir,
    pub clock: TestClock,
    pub workspace: Workspace,
}

pub fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let clock = TestClock::new(START.parse().unwrap());
    let workspace = Workspace::open(dir.path(), clock.clone())
        .unwrap()
        .with_id_source(SeededIds::new(77));
    Env {
        dir,
        clock,
        workspace,
    }
}

impl Env {
    /// Adds the sample resume to the library and opens it.
    pub fn open_sample(&self) -> Session {
        let id = self.workspace.create_from_draft(alex_morgan()).unwrap();
        self.workspace.open_session(&id).unwrap()
    }

    /// Moves the clock forward and returns the new time.
    pub fn advance_ms(&self, millis: i64) -> Timestamp {
        let now = self
            .now()
            .checked_add(SignedDuration::from_millis(millis))
            .unwrap();
        self.clock.set(now);
        now
    }

    pub fn now(&self) -> Timestamp {
        rg_store::Clock::now(&self.clock)
    }
}

pub fn lang(tag: &str) -> LangTag {
    tag.parse().unwrap()
}

pub fn version_id(resume: &Resume, name: &str) -> NodeId {
    resume
        .versions
        .iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("no version {name}"))
        .id
        .clone()
}

pub fn section_id(resume: &Resume, kind: SectionKind) -> NodeId {
    resume
        .sections
        .iter()
        .find(|s| s.kind == kind)
        .unwrap_or_else(|| panic!("no section {kind:?}"))
        .id
        .clone()
}

/// The entry of the sample whose organization is `organization` in English.
pub fn job<'a>(resume: &'a Resume, organization: &str) -> &'a Entry {
    resume
        .sections
        .iter()
        .filter_map(|s| match &s.body {
            SectionBody::Entries(entries) => Some(entries),
            _ => None,
        })
        .flatten()
        .find(|e| e.organization.get(&lang("en")) == Some(organization))
        .unwrap_or_else(|| panic!("no entry at {organization}"))
}

/// The content of a resume without the stamps a save changes.
pub fn content(resume: &Resume) -> Resume {
    let mut copy = resume.clone();
    copy.modified = alex_morgan().modified;
    copy
}
