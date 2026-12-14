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

/// The PDF variants every extractor is required to read correctly. The letter-spaced variant uses
/// the themes' maximum of 0.08 em, which `pdfminer.six` still reads as whole words.
fn variants() -> Vec<(&'static str, Features)> {
    let off = Features::default();
    vec![
        ("plain", off),
        (
            "letter-spaced-headings",
            Features {
                letter_spaced_headings: true,
                ..off
            },
        ),
        (
            "separated-contacts",
            Features {
                separated_contacts: true,
                ..off
            },
        ),
        (
            "dark-header",
            Features {
                dark_header: true,
                ..off
            },
        ),
        (
            "timeline",
            Features {
                timeline: true,
                ..off
            },
        ),
        ("all-features", Features::all()),
    ]
}

#[test]
#[ignore = "needs tools/ats-check environment"]
fn external_extractors_read_the_pdfs_as_the_scene_reads() {
    let out = workspace().join("target/ats");
    std::fs::create_dir_all(&out).expect("output directory");
    let script = workspace().join("tools/ats-check/run.sh");
    let mut broken = Vec::new();
    for (name, features) in variants() {
        let (document, expected) = common::resume(features);
        let bytes = pdf(&document, &rg_scene::Images::new(), &PdfOptions::default())
            .expect("the fixture exports");
        let path = out.join(format!("{name}.pdf"));
        std::fs::write(&path, bytes).expect("write PDF");
        std::fs::write(path.with_extension("json"), expected.to_json()).expect("write JSON");

        let output = Command::new(&script)
            .arg(&path)
            .output()
            .expect("run tools/ats-check/run.sh");
        println!("{}", String::from_utf8_lossy(&output.stdout));
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        if !output.status.success() {
            broken.push(name);
        }
    }
    assert!(
        broken.is_empty(),
        "an extractor disagrees with the scene for: {broken:?}"
    );
}
