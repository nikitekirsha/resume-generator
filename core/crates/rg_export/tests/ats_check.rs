//! Writes PDFs of hand-built resumes to `target/ats/` and runs the external extractors over them
//! with `tools/ats-check/run.sh`. Needs the `tools/ats-check` environment (Python venv, poppler),
//! so it is ignored by default:
//!
//! `cargo test -p rg_export --test ats_check -- --ignored --nocapture`

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::Features;
use rg_export::{PdfOptions, pdf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A PDF variant and whether every extractor is required to read it correctly. Only the
/// combination of all features is reported, not required. The letter-spaced variant uses the
/// design's maximum of 0.08 em, which `pdfminer.six` still reads as whole words. The dates-left
/// variant has the dates in a left column on the line below the title, so no line starts with
/// them; `pdfminer.six` is the one extractor that still reads that column before the title (it
/// orders text boxes by their corner coordinates), see "Export" in docs/architecture.md.
fn variants() -> Vec<(&'static str, Features, bool)> {
    let off = Features::default();
    vec![
        ("plain", off, true),
        (
            "letter-spaced-headings",
            Features {
                letter_spaced_headings: true,
                ..off
            },
            true,
        ),
        (
            "separated-contacts",
            Features {
                separated_contacts: true,
                ..off
            },
            true,
        ),
        (
            "dates-left",
            Features {
                dates_left: true,
                ..off
            },
            true,
        ),
        (
            "dark-header",
            Features {
                dark_header: true,
                ..off
            },
            true,
        ),
        (
            "timeline",
            Features {
                timeline: true,
                ..off
            },
            true,
        ),
        ("all-features", Features::all(), false),
    ]
}

#[test]
#[ignore = "needs tools/ats-check environment"]
fn external_extractors_read_the_pdfs_as_the_scene_reads() {
    let out = workspace().join("target/ats");
    std::fs::create_dir_all(&out).expect("output directory");
    let script = workspace().join("../tools/ats-check/run.sh");
    let mut broken = Vec::new();
    for (name, features, required) in variants() {
        let (document, expected) = common::resume(features);
        let bytes = pdf(&document, &PdfOptions::default()).expect("the fixture exports");
        let path = out.join(format!("{name}.pdf"));
        std::fs::write(&path, bytes).expect("write PDF");
        std::fs::write(path.with_extension("json"), expected.to_json()).expect("write JSON");

        let output = Command::new(&script)
            .arg(&path)
            .output()
            .expect("run tools/ats-check/run.sh");
        println!("{}", String::from_utf8_lossy(&output.stdout));
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        if required && !output.status.success() {
            broken.push(name);
        }
    }
    assert!(
        broken.is_empty(),
        "an extractor disagrees with the scene for: {broken:?}"
    );
}
