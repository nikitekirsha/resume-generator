//! Developer tools that are not part of the application.
//!
//! # `scene-fixtures`
//!
//! Writes the scenes the Dart painter is tested with, so the screen and the PDF can be compared
//! glyph for glyph without the native library:
//!
//! ```text
//! cargo run -p rg_devtools --bin scene-fixtures -- ../packages/rg_page/test/fixtures
//! ```
//!
//! (run in `core/`). The sample resume (the first version of the `rg_model` fixture, English) is
//! laid out in every built-in theme on A4, and the output directory receives
//!
//! - `<theme>.scene.json`: the [`rg_scene::Document`] as the bridge would send it,
//! - `<theme>.png`: the first page rendered by `rg_raster` at 4/3 pixels per point, which is one
//!   point per CSS pixel at 100 % on screen,
//! - `glyphs.json`: the outlines of every (font, glyph) the scenes use, in font units with y
//!   pointing up: `{"fonts": {"<font id>": {"units_per_em": n, "glyphs": {"<glyph id>": [[op,
//!   ...coordinates], ...]}}}}` where `op` is `"M"`, `"L"`, `"Q"`, `"C"` or `"Z"`.
//!
//! Regenerate the files when layout, themes or fonts change visibly; the Dart tests compare the
//! painter with the PNGs.

pub mod fixtures;
