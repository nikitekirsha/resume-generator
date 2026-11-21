//! Building the scene fixtures: the scenes, their rasterized pages and the glyph outlines.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::{fs, io};

use rg_fonts::{FontId, GlyphId, PathCommand, outline, units_per_em};
use rg_layout::{LayoutOptions, Layouter};
use rg_model::fixtures::alex_morgan;
use rg_model::{LangTag, PageSize, resolve};
use rg_scene::{Document, Item};
use rg_theme::builtin;
use serde_json::{Map, Number, Value, json};

/// Pixels per point of the rendered pages: 1 pt = 4/3 px, as on screen at 100 %.
pub const PIXELS_PER_POINT: f32 = 4.0 / 3.0;

/// Why the fixtures could not be written.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The language of the sample is not a valid tag.
    #[error("invalid language tag: {0}")]
    Language(#[from] rg_model::ParseError),
    /// A file or directory could not be written.
    #[error("cannot write {path}: {source}")]
    Write {
        /// The file.
        path: String,
        /// What failed.
        source: io::Error,
    },
    /// A scene could not be serialized.
    #[error("cannot serialize {what}: {source}")]
    Serialize {
        /// What was serialized.
        what: String,
        /// What failed.
        source: serde_json::Error,
    },
}

/// Lays out the sample resume in every built-in theme and writes the fixtures to `out`.
pub fn write_all(out: &Path) -> Result<(), Error> {
    fs::create_dir_all(out).map_err(|source| write_error(out, source))?;
    let resume = alex_morgan();
    let version = resume.versions[0].id.clone();
    let lang = LangTag::parse("en")?;
    let resolved = resolve(&resume, &version, &lang);
    let mut layouter = Layouter::new();
    let mut used: BTreeMap<FontId, BTreeSet<GlyphId>> = BTreeMap::new();
    for theme in builtin() {
        let layout = layouter.layout(&resolved, theme, PageSize::A4, &LayoutOptions::default());
        collect_glyphs(&layout.document, &mut used);
        let scene = serde_json::to_vec(&layout.document).map_err(|source| Error::Serialize {
            what: format!("the scene of {}", theme.id),
            source,
        })?;
        write(&out.join(format!("{}.scene.json", theme.id)), &scene)?;
        if let Some(page) = layout.document.pages.first() {
            let png = rg_raster::render_png(page, PIXELS_PER_POINT);
            write(&out.join(format!("{}.png", theme.id)), &png)?;
        }
    }
    let glyphs = serde_json::to_vec(&glyph_outlines(&used)).map_err(|source| Error::Serialize {
        what: "the glyph outlines".to_owned(),
        source,
    })?;
    write(&out.join("glyphs.json"), &glyphs)
}

fn collect_glyphs(document: &Document, used: &mut BTreeMap<FontId, BTreeSet<GlyphId>>) {
    for page in &document.pages {
        for item in &page.items {
            if let Item::Text(run) = item {
                used.entry(run.font)
                    .or_default()
                    .extend(run.glyphs.iter().map(|glyph| GlyphId::from(glyph.id)));
            }
        }
    }
}

/// The `glyphs.json` value for the glyphs in `used`.
fn glyph_outlines(used: &BTreeMap<FontId, BTreeSet<GlyphId>>) -> Value {
    let mut fonts = Map::new();
    for (&font, glyphs) in used {
        let outlines: Map<String, Value> = glyphs
            .iter()
            .map(|&glyph| (glyph.to_string(), commands_json(&outline(font, glyph))))
            .collect();
        fonts.insert(
            font.raw().to_string(),
            json!({ "units_per_em": units_per_em(font), "glyphs": outlines }),
        );
    }
    json!({ "fonts": fonts })
}

fn commands_json(commands: &[PathCommand]) -> Value {
    let op = |name: &str, coordinates: &[f32]| {
        let mut entry = vec![Value::from(name)];
        entry.extend(coordinates.iter().map(|&c| number(c)));
        Value::Array(entry)
    };
    Value::Array(
        commands
            .iter()
            .map(|command| match *command {
                PathCommand::MoveTo(x, y) => op("M", &[x, y]),
                PathCommand::LineTo(x, y) => op("L", &[x, y]),
                PathCommand::QuadTo(cx, cy, x, y) => op("Q", &[cx, cy, x, y]),
                PathCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                    op("C", &[c1x, c1y, c2x, c2y, x, y])
                }
                PathCommand::Close => op("Z", &[]),
            })
            .collect(),
    )
}

/// A coordinate as the shortest number: an integer when it is one, else rounded to 1/100 unit.
#[expect(
    clippy::cast_possible_truncation,
    reason = "font coordinates are far below the i64 range"
)]
fn number(value: f32) -> Value {
    let rounded = (f64::from(value) * 100.0).round() / 100.0;
    if rounded.fract() == 0.0 {
        Value::from(rounded as i64)
    } else {
        Number::from_f64(rounded).map_or(Value::Null, Value::Number)
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    fs::write(path, bytes).map_err(|source| write_error(path, source))
}

fn write_error(path: &Path, source: io::Error) -> Error {
    Error::Write {
        path: path.display().to_string(),
        source,
    }
}
