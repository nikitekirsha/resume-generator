//! Lays out the sample resume in every built-in theme, writes each PDF to `target/ats/themes/`
//! and runs the external extractors over it with `tools/ats-check/run.sh`. The expectations
//! (name, contacts, headings, entries with dates, reading order) are read from the structure the
//! layout built, so the test checks that every extractor reads what the layout drew. Needs the
//! `tools/ats-check` environment, so it is ignored by default:
//!
//! `cargo test -p rg_export --test themes_ats -- --ignored --nocapture`

use std::path::{Path, PathBuf};
use std::process::Command;

use rg_export::{PdfOptions, pdf};
use rg_layout::{LayoutOptions, Layouter};
use rg_model::fixtures::alex_morgan;
use rg_model::resolve::ResolvedBody;
use rg_model::{LangTag, PageSize, Photo, PhotoType, ResolvedResume, resolve};
use rg_scene::{Document, Images, Item, ItemRef, Role, SourceTarget, StructNode, ValueKind};
use rg_theme::{ContactsLayout, LinkDisplay, Theme, ThemeCustomization, builtin};

const PHOTO: &str = "photo-0123abcd.jpg";

/// A portrait-sized JPEG with some texture, as a stored photo is.
fn photo_jpeg() -> Vec<u8> {
    let shade = |v: u32| u8::try_from(v % 256).unwrap_or(u8::MAX);
    let picture = image::RgbImage::from_fn(600, 600, |x, y| {
        image::Rgb([shade(x), shade(y), shade(x + y)])
    });
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
        .encode_image(&picture)
        .expect("JPEG");
    out
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run_text(document: &Document, item: ItemRef) -> Option<&str> {
    match &document.pages[item.page as usize].items[item.item as usize] {
        Item::Text(run) => Some(run.text.as_str()),
        _ => None,
    }
}

/// The text a node shows directly, runs joined without separators.
fn own_text(document: &Document, node: &StructNode) -> String {
    node.own_items()
        .filter_map(|item| run_text(document, item))
        .collect()
}

/// The expectations `tools/ats-check/check.py` reads, taken from the document structure.
/// `texts` are the ones with bold words and links, which must read as if they had none.
fn expectations(document: &Document, texts: &[String]) -> serde_json::Value {
    let mut name = String::new();
    let mut contacts = Vec::new();
    let mut headings = Vec::new();
    let mut entries = Vec::new();
    let mut order = Vec::new();
    document.structure.walk(&mut |node| match node.role {
        Role::H1 => name = own_text(document, node),
        // Contacts are the spans before the first heading.
        Role::Span if headings.is_empty() => contacts.push(own_text(document, node)),
        Role::H2 => {
            let heading = own_text(document, node);
            order.push(heading.clone());
            headings.push(heading);
        }
        Role::H3 => {
            // The title line reads "Title · Organization" plus the dates. The organization is
            // unique on the page, while a title may repeat the headline.
            let mut texts = Vec::new();
            let mut dates = String::new();
            node.walk_items(&mut |parent, item| {
                if parent.role == Role::Artifact {
                    return;
                }
                if let Item::Text(run) =
                    &document.pages[item.page as usize].items[item.item as usize]
                {
                    let is_dates = run.source.as_ref().is_some_and(|source| {
                        matches!(
                            source.target,
                            SourceTarget::Value {
                                value: ValueKind::Dates,
                                ..
                            }
                        )
                    });
                    if is_dates {
                        dates.push_str(&run.text);
                    } else if !run.text.trim().is_empty() {
                        texts.push(run.text.clone());
                    }
                }
            });
            let key = texts.last().cloned().unwrap_or_default();
            order.push(key.clone());
            entries.push(serde_json::json!({"title": key, "dates": dates}));
        }
        _ => {}
    });
    let find = |predicate: &dyn Fn(&str) -> bool| {
        contacts
            .iter()
            .find(|c| predicate(c))
            .cloned()
            .unwrap_or_default()
    };
    serde_json::json!({
        "name": name,
        "email": find(&|c| c.contains('@')),
        "phone": find(&|c| c.starts_with('+')),
        "linkedin": find(&|c| c.contains("linkedin")),
        "headings": headings,
        "entries": entries,
        "order": order,
        "texts": texts,
    })
}

/// Makes words in the middle of the summary and of the first bullet bold and links others, and
/// returns the two texts.
fn style_texts(resolved: &mut ResolvedResume) -> Vec<String> {
    let mut styled = Vec::new();
    for section in &mut resolved.sections {
        let text = match &mut section.body {
            ResolvedBody::Prose(prose) => &mut prose.text,
            ResolvedBody::Entries(entries) if styled.len() == 1 => {
                &mut entries[0].bullets[0].text.text
            }
            _ => continue,
        };
        let words: Vec<_> = text
            .split_whitespace()
            .map(|word| {
                let start = word.as_ptr() as usize - text.as_ptr() as usize;
                start..start + word.trim_end_matches([',', '.', ':']).len()
            })
            .collect();
        text.set_bold(&words[2], true);
        text.set_link(&(words[4].start..words[6].end), Some("example.com/work"));
        text.set_bold(&words[6], true);
        text.set_bold(&words[words.len() - 1], true);
        styled.push(text.to_string());
    }
    assert_eq!(styled.len(), 2);
    styled
}

#[test]
#[ignore = "needs tools/ats-check environment"]
fn every_builtin_theme_reads_correctly_in_every_extractor() {
    let out = workspace().join("target/ats/themes");
    std::fs::create_dir_all(&out).expect("output directory");
    let script = workspace().join("tools/ats-check/run.sh");
    let resume = alex_morgan();
    let mut layouter = Layouter::new();
    let mut broken = Vec::new();
    // The same resume in English and in German: the expectations come from the structure, so the
    // German headings and "heute" need no special handling. The English one also with a photo,
    // which the extractors must read past.
    let mut images = Images::new();
    images.insert_jpeg(PHOTO, photo_jpeg());
    // One more has bold words and links inside its texts.
    for (language, photo, styled) in [
        ("en", false, false),
        ("de", false, false),
        ("en", true, false),
        ("en", false, true),
    ] {
        let mut resume = resume.clone();
        if photo {
            resume.header.photo = Some(Photo {
                file: PHOTO.to_owned(),
                media_type: PhotoType::Jpeg,
            });
            resume.versions[0].design.photo_visible = true;
        }
        let mut resolved = resolve(
            &resume,
            &resume.versions[0].id,
            &LangTag::parse(language).expect("valid tag"),
        );
        let texts = if styled {
            style_texts(&mut resolved)
        } else {
            Vec::new()
        };
        let options = LayoutOptions::for_resume(&resolved);
        // The English one without a photo also with the contacts one on each line and in two
        // columns, their links short: the extractors must still read each contact whole.
        let arranged = language == "en" && !photo && !styled;
        let looks: Vec<(String, Theme)> = builtin()
            .iter()
            .flat_map(|theme| {
                let arrangements = [
                    ("-lines", ContactsLayout::Lines),
                    ("-columns", ContactsLayout::Columns),
                ];
                let own = arrangements.into_iter().filter(move |_| arranged).map(
                    move |(suffix, contacts)| {
                        let look = theme.customized(&ThemeCustomization {
                            contacts: Some(contacts),
                            links: Some(LinkDisplay::Short),
                            ..ThemeCustomization::default()
                        });
                        (format!("{}{suffix}", theme.id), look)
                    },
                );
                std::iter::once((theme.id.clone(), theme.clone())).chain(own)
            })
            .collect();
        for (id, theme) in &looks {
            let layout = layouter.layout(&resolved, theme, PageSize::A4, &options);
            let bytes =
                pdf(&layout.document, &images, &PdfOptions::default()).expect("the layout exports");
            let suffix = match (photo, styled) {
                (true, _) => "-photo",
                (_, true) => "-styled",
                _ => "",
            };
            let name = format!("{id}-{language}{suffix}");
            let path = out.join(format!("{name}.pdf"));
            std::fs::write(&path, bytes).expect("write PDF");
            let expected = expectations(&layout.document, &texts);
            std::fs::write(
                path.with_extension("json"),
                serde_json::to_string_pretty(&expected).expect("JSON"),
            )
            .expect("write JSON");

            let output = Command::new(&script)
                .arg(&path)
                .output()
                .expect("run tools/ats-check/run.sh");
            println!("== {name}\n{}", String::from_utf8_lossy(&output.stdout));
            if !output.status.success() {
                eprintln!("{}", String::from_utf8_lossy(&output.stderr));
                broken.push(name);
            }
        }
    }
    assert!(
        broken.is_empty(),
        "an extractor disagrees with the layout for: {broken:?}"
    );
}
