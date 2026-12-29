//! Shaping and line breaking of styled text with `parley`.
//!
//! Every font file is registered under its own family name (`rg-<number>`), so a style names an
//! exact file and parley never matches weights or falls back by itself: the bundled files at the
//! start, a font found on the system when a character first needs it. Fallback for characters a
//! file lacks is decided here per character with `rg_fonts::font_for` and expressed as a style
//! range. Ligatures are off, kerning stays on, there is no hyphenation.

use std::collections::HashMap;
use std::ops::Range;

use parley::fontique::{Blob, Collection, CollectionOptions, FontInfoOverride, SourceCache};
use parley::style::{
    FontFamily, FontFeatures, FontStyle, FontWeight, LineHeight as ParleyLineHeight, OverflowWrap,
    TextStyle,
};
use parley::{BaseDirection, FontContext, Layout, LayoutContext, PositionedLayoutItem};
use rg_fonts::{FontId, advance, font_bytes, font_for, fonts, glyph_id, units_per_em};
use rg_scene::{Color, SourceTarget};

/// How tall the lines of a text are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum LineHeight {
    /// The font's own: ascent, descent and line gap.
    Font,
    /// A multiple of the font size.
    Multiple(f32),
}

/// Where the shown text of a segment comes from.
#[derive(Debug, Clone)]
pub(crate) enum Origin {
    /// Text the user can edit.
    Source {
        /// The field or value.
        target: SourceTarget,
        /// The part of the source text the segment shows, as stored (before case transforms,
        /// formatting).
        text: String,
        /// Where that part begins in the source text, in bytes.
        start: usize,
        /// The shown text is generated, not stored.
        generated: bool,
    },
    /// The hint of an empty field, shown instead of its text for the editor.
    Placeholder {
        /// The empty field or value.
        target: SourceTarget,
    },
    /// No source: separators, bullets, ": " and ", " between fields.
    Plain,
}

/// A piece of a paragraph in one style.
#[derive(Debug, Clone)]
pub(crate) struct Seg {
    /// The text as shown.
    pub text: String,
    /// The exact font file; characters it lacks are set in the family's fallback.
    pub font: FontId,
    /// Font size in points.
    pub size: f32,
    /// Fill color.
    pub color: Color,
    /// Extra space after every letter.
    pub letter_spacing: f32,
    /// Line height.
    pub line_height: LineHeight,
    /// Where the text comes from.
    pub origin: Origin,
}

/// One shaped piece of a line: a run of glyphs in one font from one segment.
#[derive(Debug, Clone)]
pub(crate) struct ShapedRun {
    /// Index of the segment.
    pub seg: usize,
    /// The font the glyphs are from.
    pub font: FontId,
    /// Byte range of the segment text this run shows.
    pub text: Range<usize>,
    /// Pen position of the run start, from the paragraph's left edge.
    pub x: f32,
    /// The glyphs; `x` is from the paragraph's left edge, `cluster` is a byte range of the
    /// segment text.
    pub glyphs: Vec<ShapedGlyph>,
}

/// One shaped glyph.
#[derive(Debug, Clone)]
pub(crate) struct ShapedGlyph {
    pub id: u16,
    pub x: f32,
    pub dy: f32,
    pub advance: f32,
    pub cluster: Range<usize>,
}

/// One line of a shaped paragraph.
#[derive(Debug, Clone)]
pub(crate) struct ShapedLine {
    /// Top of the line box from the paragraph top.
    pub top: f32,
    /// Height of the line box.
    pub height: f32,
    /// Baseline from the paragraph top.
    pub baseline: f32,
    /// Width of the content without trailing spaces.
    pub width: f32,
    /// Byte range of the paragraph text the line holds, empty for the line after a final
    /// break; `None` for a line put together from separately shaped pieces.
    pub text: Option<Range<usize>>,
    /// The runs left to right.
    pub runs: Vec<ShapedRun>,
}

/// A shaped paragraph.
#[derive(Debug, Clone)]
pub(crate) struct Shaped {
    pub lines: Vec<ShapedLine>,
    /// Characters no font can print, with the segment they are in, in text order: they show
    /// as the missing-glyph box of the segment's font.
    pub unprintable: Vec<(usize, char)>,
}

impl Shaped {
    /// The width of the widest line.
    pub fn width(&self) -> f32 {
        self.lines.iter().map(|l| l.width).fold(0.0, f32::max)
    }
}

/// The reusable shaping state: fonts registered once, contexts kept between calls.
pub(crate) struct Shaper {
    fonts: FontContext,
    context: LayoutContext<u32>,
    layout: Layout<u32>,
    family_names: HashMap<FontId, String>,
    font_by_blob: HashMap<u64, FontId>,
    /// The font that shows a character requested in a font; `None` when nothing prints it.
    fallbacks: HashMap<(FontId, char), Option<FontId>>,
    /// The language of the text (a BCP 47 tag): it chooses between the regional styles of
    /// Chinese characters and how Chinese and Japanese lines break.
    lang: String,
    /// Whether the language is written right to left: paragraphs then start at the right.
    rtl: bool,
}

/// The common, contextual, discretionary and historic ligatures, off. Parley reads the CSS
/// syntax (`"liga" 0`); a malformed list is silently ignored, which left PT Sans "fl" and "fi"
/// ligatures on and made their second letter vanish from the extracted text.
const NO_LIGATURES: &str = r#""liga" 0, "clig" 0, "dlig" 0, "hlig" 0"#;

impl Shaper {
    pub fn new() -> Self {
        let fonts_cx = FontContext {
            collection: Collection::new(CollectionOptions {
                shared: false,
                system_fonts: false,
            }),
            source_cache: SourceCache::default(),
        };
        let mut shaper = Self {
            fonts: fonts_cx,
            context: LayoutContext::new(),
            layout: Layout::new(),
            family_names: HashMap::new(),
            font_by_blob: HashMap::new(),
            fallbacks: HashMap::new(),
            lang: String::new(),
            rtl: false,
        };
        for font in fonts() {
            shaper.register(font.id);
        }
        shaper
    }

    /// Makes `font` known to parley under its own family name.
    fn register(&mut self, font: FontId) {
        if self.family_names.contains_key(&font) {
            return;
        }
        let name = format!("rg-{}", font.raw());
        let blob = Blob::new(font_bytes(font));
        let blob_id = blob.id();
        self.fonts.collection.register_fonts(
            blob,
            Some(FontInfoOverride {
                family_name: Some(&name),
                weight: Some(FontWeight::NORMAL),
                style: Some(FontStyle::Normal),
                ..FontInfoOverride::default()
            }),
        );
        self.font_by_blob.insert(blob_id, font);
        self.family_names.insert(font, name);
    }

    /// Sets the language of the text that follows (a BCP 47 tag).
    pub fn set_language(&mut self, lang: &str) {
        if self.lang != lang {
            lang.clone_into(&mut self.lang);
            self.rtl = is_right_to_left(lang);
            // Which installed font shows a character can depend on the language.
            self.fallbacks.clear();
        }
    }

    /// Whether the text is in a language written right to left.
    pub fn is_rtl(&self) -> bool {
        self.rtl
    }

    /// The font file that shows `ch` for text requested in `font`: the file itself, the same
    /// face of the fallback family, or a font installed on the system; `None` when nothing can
    /// print it.
    fn font_for(&mut self, font: FontId, ch: char) -> Option<FontId> {
        if let Some(found) = self.fallbacks.get(&(font, ch)) {
            return *found;
        }
        let chosen = font_for(font, ch, &self.lang);
        self.fallbacks.insert((font, ch), chosen);
        chosen
    }

    /// Whether the font has a glyph for `ch` (the registry's face, no fallback).
    pub fn has_glyph(font: FontId, ch: char) -> bool {
        glyph_id(font, ch).is_some()
    }

    /// Whether text requested in `font` shows `ch` as a glyph, from the font or a fallback.
    pub fn can_show(&self, font: FontId, ch: char) -> bool {
        font_for(font, ch, &self.lang).is_some()
    }

    /// Shapes `segments` as one paragraph. With a `width` the paragraph breaks into lines that
    /// fit it, where there are break opportunities and inside a word wider than the line;
    /// without, it is one line.
    pub fn shape(&mut self, segments: &[Seg], width: Option<f32>) -> Shaped {
        // Text in a right-to-left language reads from the right even where it starts with a
        // word in Latin letters; elsewhere each paragraph takes the direction of its first letter.
        let direction = if self.rtl {
            BaseDirection::Rtl
        } else {
            BaseDirection::Auto
        };
        self.shape_in(segments, width, direction)
    }

    /// Shapes `segments` as one line in the direction of its first letter, whatever the
    /// language: a phone number or an address among right-to-left text keeps its order.
    pub fn shape_own_direction(&mut self, segments: &[Seg]) -> Shaped {
        self.shape_in(segments, None, BaseDirection::Auto)
    }

    fn shape_in(
        &mut self,
        segments: &[Seg],
        width: Option<f32>,
        direction: BaseDirection,
    ) -> Shaped {
        let text: String = segments.iter().map(|s| s.text.as_str()).collect();
        if text.is_empty() {
            return Shaped {
                lines: Vec::new(),
                unprintable: Vec::new(),
            };
        }
        let (ranges, unprintable) = self.font_ranges(segments);

        // The root style is the strut every line box is at least as tall as: make it empty so
        // only the segments' own metrics count.
        let root = TextStyle {
            font_size: 1.0,
            line_height: ParleyLineHeight::Absolute(0.0),
            font_features: FontFeatures::from(NO_LIGATURES),
            locale: parley::Language::parse(&self.lang).ok(),
            ..TextStyle::default()
        };
        let mut builder = self
            .context
            .tree_builder(&mut self.fonts, 1.0, false, &root);
        builder.set_base_direction(direction);
        for (range, index, font) in &ranges {
            let seg = &segments[*index];
            let name = self.family_names.get(font).map_or("", String::as_str);
            builder.push_style_span(TextStyle {
                font_family: FontFamily::named(name),
                font_size: seg.size,
                font_features: FontFeatures::from(NO_LIGATURES),
                locale: parley::Language::parse(&self.lang).ok(),
                // A word wider than the line breaks at its edge rather than running past it.
                overflow_wrap: OverflowWrap::Anywhere,
                letter_spacing: seg.letter_spacing,
                line_height: match seg.line_height {
                    LineHeight::Font => ParleyLineHeight::MetricsRelative(1.0),
                    LineHeight::Multiple(m) => ParleyLineHeight::FontSizeRelative(m),
                },
                brush: u32::try_from(*index).unwrap_or(u32::MAX),
                ..TextStyle::default()
            });
            builder.push_text(&text[range.clone()]);
            builder.pop_style_span();
        }
        builder.build_into(&mut self.layout);
        self.layout.break_all_lines(width);

        Shaped {
            lines: self.read_lines(segments),
            unprintable,
        }
    }

    /// The font of every run of characters: a segment's text split where the font changes
    /// because of fallback; and the characters no font prints, with their segment. Needs
    /// `&mut self` for the fallback cache and the fonts it registers.
    #[allow(clippy::type_complexity)] // two lists built in one pass
    fn font_ranges(
        &mut self,
        segments: &[Seg],
    ) -> (Vec<(Range<usize>, usize, FontId)>, Vec<(usize, char)>) {
        let mut ranges: Vec<(Range<usize>, usize, FontId)> = Vec::new();
        let mut unprintable = Vec::new();
        let mut start = 0;
        for (index, seg) in segments.iter().enumerate() {
            let mut run_start = start;
            let mut run_font = None;
            for (offset, ch) in seg.text.char_indices() {
                let font = self.font_for(seg.font, ch).unwrap_or_else(|| {
                    unprintable.push((index, ch));
                    seg.font
                });
                self.register(font);
                match run_font {
                    Some(current) if current == font => {}
                    Some(current) => {
                        ranges.push((run_start..start + offset, index, current));
                        run_start = start + offset;
                        run_font = Some(font);
                    }
                    None => run_font = Some(font),
                }
            }
            if let Some(font) = run_font {
                ranges.push((run_start..start + seg.text.len(), index, font));
            }
            start += seg.text.len();
        }
        (ranges, unprintable)
    }

    /// The lines of the laid-out paragraph as runs of glyphs with positions and clusters.
    fn read_lines(&self, segments: &[Seg]) -> Vec<ShapedLine> {
        let mut starts = Vec::with_capacity(segments.len());
        let mut offset = 0;
        for seg in segments {
            starts.push(offset);
            offset += seg.text.len();
        }

        let mut lines = Vec::new();
        for line in self.layout.lines() {
            let metrics = *line.metrics();
            let mut runs = Vec::new();
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                    continue;
                };
                let seg = glyph_run.style().brush as usize;
                let Some(&font) = self.font_by_blob.get(&glyph_run.run().font().data.id()) else {
                    continue;
                };
                let seg_start = starts[seg];
                let style_index = glyph_run.style_index();
                let mut positioned = glyph_run.positioned_glyphs();
                let mut glyphs = Vec::new();
                let mut covered: Option<Range<usize>> = None;
                for cluster in glyph_run.run().visual_clusters() {
                    if cluster.style_index() != style_index {
                        continue;
                    }
                    let range = cluster.text_range();
                    let local = range.start - seg_start..range.end - seg_start;
                    covered = Some(match covered {
                        Some(c) => c.start.min(local.start)..c.end.max(local.end),
                        None => local.clone(),
                    });
                    for _ in cluster.glyphs() {
                        let Some(glyph) = positioned.next() else {
                            break;
                        };
                        glyphs.push(ShapedGlyph {
                            id: u16::try_from(glyph.id).unwrap_or(0),
                            x: glyph.x,
                            dy: glyph.y - glyph_run.baseline(),
                            advance: glyph.advance,
                            cluster: local.clone(),
                        });
                    }
                }
                let Some(text_range) = covered else {
                    continue;
                };
                runs.push(ShapedRun {
                    seg,
                    font,
                    text: text_range,
                    x: glyph_run.offset(),
                    glyphs,
                });
            }
            let width_change = keep_word_gaps(&mut runs, segments);
            lines.push(ShapedLine {
                top: metrics.block_min_coord,
                height: metrics.line_height,
                baseline: metrics.baseline,
                width: metrics.advance - metrics.hanging_advance + width_change,
                text: Some(line.text_range()),
                runs,
            });
        }
        lines
    }
}

/// Gives every space and every glyph before a space the font's own advance, so that word gaps are
/// never narrower than the font draws them, and returns how much wider the content of the line
/// became. What follows moves to the right.
///
/// Two things shrink a word gap: tight letter spacing, which takes its share off the space too,
/// and kerning pairs with a space (PT Sans kerns "comma, space" and "space, en dash"). Text
/// extractors that go by geometry read a gap of less than about a fifth of an em as no space:
/// `pdftotext -raw` returns "`AlexMorgan`" for a name set at -0.02 em and "Berlin,Germany" for
/// PT Sans. The letters stay as tight as the theme asks; only the gaps are kept.
fn keep_word_gaps(runs: &mut [ShapedRun], segments: &[Seg]) -> f32 {
    let (mut shift, mut content_shift) = (0.0, 0.0);
    for run in runs {
        let seg = &segments[run.seg];
        let scale = seg.size / f32::from(units_per_em(run.font)).max(1.0);
        let is_space: Vec<bool> = run
            .glyphs
            .iter()
            .map(|glyph| seg.text[glyph.cluster.clone()].trim().is_empty())
            .collect();
        run.x += shift;
        for (index, glyph) in run.glyphs.iter_mut().enumerate() {
            glyph.x += shift;
            let next_is_space = is_space.get(index + 1).copied().unwrap_or(false);
            if (is_space[index] || next_is_space)
                && let Some(natural) = advance(run.font, u32::from(glyph.id))
            {
                // A space never takes negative letter spacing; other glyphs keep theirs.
                let spacing = if is_space[index] {
                    seg.letter_spacing.max(0.0)
                } else {
                    seg.letter_spacing
                };
                let wanted = natural * scale + spacing;
                shift += wanted - glyph.advance;
                glyph.advance = wanted;
            }
            if !is_space[index] {
                content_shift = shift;
            }
        }
    }
    content_shift
}

/// Languages written right to left, by their primary BCP 47 subtag.
const RIGHT_TO_LEFT: &[&str] = &[
    "ar", "ckb", "dv", "fa", "he", "iw", "ps", "sd", "ug", "ur", "yi",
];

/// Whether a language (a BCP 47 tag) is written right to left.
pub(crate) fn is_right_to_left(lang: &str) -> bool {
    let primary = lang.split(['-', '_']).next().unwrap_or_default();
    RIGHT_TO_LEFT
        .iter()
        .any(|tag| tag.eq_ignore_ascii_case(primary))
}

#[cfg(test)]
mod tests {
    use rg_fonts::{Face, Family, find};

    use super::*;

    fn seg(text: &str, font: FontId, size: f32) -> Seg {
        Seg {
            text: text.into(),
            font,
            size,
            color: Color::BLACK,
            letter_spacing: 0.0,
            line_height: LineHeight::Font,
            origin: Origin::Plain,
        }
    }

    fn face(family: Family, weight: u16, italic: bool) -> FontId {
        find(Face {
            family,
            weight,
            italic,
        })
        .unwrap()
    }

    #[test]
    fn a_short_text_is_one_line_with_a_glyph_per_character() {
        let mut engine = Shaper::new();
        let arimo = face(Family::Arimo, 400, false);
        let shaped = engine.shape(&[seg("Alex Morgan", arimo, 10.0)], Some(500.0));
        assert_eq!(shaped.lines.len(), 1);
        let glyphs: usize = shaped.lines[0].runs.iter().map(|r| r.glyphs.len()).sum();
        assert_eq!(glyphs, "Alex Morgan".len());
        assert!(shaped.width() > 40.0 && shaped.width() < 70.0);
    }

    #[test]
    fn long_text_breaks_between_words_to_fit_the_width() {
        let mut engine = Shaper::new();
        let arimo = face(Family::Arimo, 400, false);
        let text = "one two three four five six seven eight nine ten";
        let shaped = engine.shape(&[seg(text, arimo, 10.0)], Some(80.0));
        assert!(shaped.lines.len() > 2);
        assert!(shaped.lines.iter().all(|l| l.width <= 80.5));
    }

    #[test]
    fn letters_f_and_i_stay_two_glyphs_with_clusters_of_one_character() {
        let mut engine = Shaper::new();
        let arimo = face(Family::Arimo, 400, false);
        let shaped = engine.shape(&[seg("office", arimo, 20.0)], None);
        let clusters: Vec<_> = shaped.lines[0].runs[0]
            .glyphs
            .iter()
            .map(|g| g.cluster.clone())
            .collect();
        assert_eq!(clusters, vec![0..1, 1..2, 2..3, 3..4, 4..5, 5..6]);
    }

    #[test]
    fn cyrillic_in_gelasio_is_shaped_with_pt_serif_glyphs() {
        let mut engine = Shaper::new();
        let gelasio = face(Family::Gelasio, 400, false);
        let shaped = engine.shape(&[seg("Hi Жук", gelasio, 12.0)], None);
        let fonts: Vec<_> = shaped.lines[0].runs.iter().map(|r| r.font).collect();
        assert!(fonts.contains(&gelasio));
        assert!(fonts.contains(&face(Family::PtSerif, 400, false)));
    }

    #[test]
    fn segments_keep_their_own_runs_and_letter_spacing_widens_text() {
        let mut engine = Shaper::new();
        let arimo = face(Family::Arimo, 400, false);
        let plain = engine.shape(&[seg("abc", arimo, 10.0)], None).width();
        let mut spaced = seg("abc", arimo, 10.0);
        spaced.letter_spacing = 1.0;
        let wide = engine.shape(&[spaced, seg("def", arimo, 10.0)], None);
        assert_eq!(wide.lines[0].runs.len(), 2);
        assert_eq!(wide.lines[0].runs[1].seg, 1);
        assert!(wide.lines[0].runs[1].x > plain + 2.5);
    }

    #[test]
    fn a_line_is_as_tall_as_its_own_font_not_a_default_size() {
        let mut engine = Shaper::new();
        let arimo = face(Family::Arimo, 400, false);
        let small = engine.shape(&[seg("Hello", arimo, 6.0)], None).lines[0].height;
        let large = engine.shape(&[seg("Hello", arimo, 20.0)], None).lines[0].height;
        // Arimo's ascent, descent and line gap are 1.15 times its size.
        assert!((small - 6.9).abs() < 0.01 && (large - 23.0).abs() < 0.01);
    }

    #[test]
    fn a_multiple_line_height_is_a_multiple_of_the_font_size() {
        let mut engine = Shaper::new();
        let arimo = face(Family::Arimo, 400, false);
        let mut tall = seg("Hello", arimo, 10.0);
        tall.line_height = LineHeight::Multiple(1.5);
        let shaped = engine.shape(&[tall], None);
        assert!((shaped.lines[0].height - 15.0).abs() < 0.01);
    }

    fn glyphs_of(shaped: &Shaped) -> Vec<&ShapedGlyph> {
        shaped.lines[0]
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter())
            .collect()
    }

    #[test]
    fn ligatures_are_off_even_in_a_font_that_has_them() {
        let mut engine = Shaper::new();
        let pt_sans = face(Family::PtSans, 400, false);
        let shaped = engine.shape(&[seg("fluent fi", pt_sans, 10.0)], None);
        // PT Sans has fl and fi ligatures; one glyph per character means none was formed, and a
        // ligature glyph would lose its second letter in the extracted text.
        assert_eq!(glyphs_of(&shaped).len(), "fluent fi".len());
    }

    #[test]
    fn tight_letter_spacing_takes_nothing_off_a_space() {
        let mut engine = Shaper::new();
        let arimo = face(Family::Arimo, 400, false);
        let mut tight = seg("Alex Morgan", arimo, 20.0);
        tight.letter_spacing = -0.5;
        let shaped = engine.shape(&[tight], None);
        let glyphs = glyphs_of(&shaped);
        let space = glyphs[4];
        let natural =
            advance(arimo, u32::from(space.id)).unwrap() * 20.0 / f32::from(units_per_em(arimo));
        assert!((space.advance - natural).abs() < 0.001, "{}", space.advance);
        // The letters stay tight, and what follows the space moved with it.
        let letter = glyphs[0];
        let natural =
            advance(arimo, u32::from(letter.id)).unwrap() * 20.0 / f32::from(units_per_em(arimo));
        assert!(letter.advance < natural - 0.4);
        assert!((glyphs[5].x - (space.x + space.advance)).abs() < 0.001);
    }

    #[test]
    fn a_space_is_never_kerned_narrower_than_the_font_draws_it() {
        let mut engine = Shaper::new();
        let pt_sans = face(Family::PtSans, 400, false);
        let shaped = engine.shape(&[seg("Berlin, Germany", pt_sans, 10.0)], None);
        let glyphs = glyphs_of(&shaped);
        let (comma, space) = (glyphs[6], glyphs[7]);
        let scale = 10.0 / f32::from(units_per_em(pt_sans));
        for glyph in [comma, space] {
            let natural = advance(pt_sans, u32::from(glyph.id)).unwrap() * scale;
            assert!((glyph.advance - natural).abs() < 0.001);
        }
    }

    #[test]
    fn arabic_hebrew_persian_and_urdu_are_written_right_to_left() {
        for lang in ["ar", "he", "iw", "fa", "ur", "ar-EG", "he_IL"] {
            assert!(is_right_to_left(lang), "{lang}");
        }
        for lang in ["en", "ru", "ja", "hi", "arn", ""] {
            assert!(!is_right_to_left(lang), "{lang}");
        }
    }
}
