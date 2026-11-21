//! Shared setup of the store tests: a temporary root, a test clock and the sample resume.
#![allow(dead_code)] // each test crate uses a different part of these helpers

use std::fs;
use std::path::{Path, PathBuf};

use rg_model::fixtures::alex_morgan;
use rg_model::{IdSource, NodeId, Resume, SeededIds};
use rg_store::{Loaded, Store, TestClock};
use tempfile::TempDir;

pub const FIXTURE_JSON: &str = include_str!("../../../../fixtures/alex-morgan.json");
const START: &str = "2026-11-21T12:00:00Z";

pub struct Env {
    pub dir: TempDir,
    pub clock: TestClock,
    pub store: Store,
}

pub fn env() -> Env {
    let dir = TempDir::new().unwrap();
    let clock = TestClock::new(START.parse().unwrap());
    let store = Store::open(dir.path().join("Resume Generator"), clock.clone()).unwrap();
    Env { dir, clock, store }
}

impl Env {
    pub fn root(&self) -> &Path {
        self.store.root()
    }

    /// Creates the sample resume and loads it back.
    pub fn with_fixture(&self) -> Loaded {
        let resume = alex_morgan();
        self.store.create(&resume).unwrap();
        self.store.load(&resume.id).unwrap()
    }

    /// Everything below the root, as sorted `/`-separated relative paths.
    pub fn files(&self) -> Vec<String> {
        let mut out = Vec::new();
        walk(self.root(), self.root(), &mut out);
        out.sort();
        out
    }
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(root, &path, out);
        } else {
            let relative = path.strip_prefix(root).unwrap();
            let parts: Vec<_> = relative.iter().map(|p| p.to_string_lossy()).collect();
            out.push(parts.join("/"));
        }
    }
}

/// The sample resume as another resume: new id, given name.
pub fn another(name: &str, seed: u64) -> Resume {
    let mut resume = alex_morgan();
    resume.id = SeededIds::new(seed).next_id();
    name.clone_into(&mut resume.name);
    resume
}

pub fn path_of(env: &Env, file: &str) -> PathBuf {
    env.root().join(file)
}

pub fn id_of(resume: &Resume) -> NodeId {
    resume.id.clone()
}
