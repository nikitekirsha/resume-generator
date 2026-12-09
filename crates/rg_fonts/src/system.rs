//! Fonts installed on the system, for characters no bundled font has (Japanese, Chinese, Korean,
//! Arabic, Devanagari and others).
//!
//! The system's fonts are listed with `fontique` the first time a character needs one, which
//! takes a moment once per run. For a character the search asks the system which family it
//! would use for the character's script in the resume's language, then tries a list of
//! well-known families. A face is used only when it has the glyph as an outline that the PDF
//! can embed: no colour fonts, no outline formats `skrifa` cannot read, no fonts whose license
//! forbids embedding. The chosen face is copied out of its file (a collection holds several) and
//! gets the next free [`FontId`], so the page, the thumbnails and the PDF all draw it the same.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};

use fontique::{
    Collection, CollectionOptions, FallbackKey, FamilyId, FontInfo, FontStyle, FontWeight,
    FontWidth, Script, SourceCache,
};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, Tag};

use crate::outline::{face_outline, mapped_glyph};
use crate::registry::{FontBytes, FontId};
use crate::script::script_of;

/// A face of a font installed on the system, named the way the system names it, so the
/// interface's text system can find the same face.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SystemFace {
    /// The family name ("Hiragino Sans").
    pub family: String,
    /// CSS weight of the face.
    pub weight: u16,
    /// Whether the face is italic or oblique.
    pub italic: bool,
}

struct Loaded {
    face: SystemFace,
    bytes: FontBytes,
}

/// The faces found so far, in [`FontId`] order after the bundled files. Never shrinks, so an id
/// stays valid for the whole run.
fn loaded() -> &'static RwLock<Vec<Loaded>> {
    static LOADED: OnceLock<RwLock<Vec<Loaded>>> = OnceLock::new();
    LOADED.get_or_init(RwLock::default)
}

/// How many faces were found on the system so far.
pub(crate) fn count() -> usize {
    loaded()
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .len()
}

/// The bytes of a face found on the system.
pub(crate) fn bytes(id: FontId) -> Option<FontBytes> {
    let index = id.system_index()?;
    let loaded = loaded().read().unwrap_or_else(PoisonError::into_inner);
    loaded.get(index).map(|font| Arc::clone(&font.bytes))
}

/// The face a font id names when it is a font found on the system; `None` for a bundled file.
pub fn system_face(id: FontId) -> Option<SystemFace> {
    let index = id.system_index()?;
    let loaded = loaded().read().unwrap_or_else(PoisonError::into_inner);
    loaded.get(index).map(|font| font.face.clone())
}

/// A face installed on the system that has `ch`, as close to `weight` and `italic` as the
/// family allows; `lang` (a BCP 47 tag) picks between the regional styles of Chinese
/// characters. `None` when no installed font can print the character.
pub(crate) fn find(ch: char, lang: &str, weight: u16, italic: bool) -> Option<FontId> {
    static FINDER: OnceLock<Mutex<Finder>> = OnceLock::new();
    FINDER
        .get_or_init(|| Mutex::new(Finder::new()))
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .find(ch, lang, weight, italic)
}

/// Families tried after the one the system suggests, in this order; families that are not
/// installed are skipped. Chinese, Japanese and Korean families are tried in the order the
/// resume's language prefers (see [`cjk_order`]).
const JAPANESE: &[&str] = &[
    "Hiragino Sans",
    "Hiragino Kaku Gothic ProN",
    "Yu Gothic",
    "Meiryo",
    "MS Gothic",
    "Noto Sans CJK JP",
    "Noto Sans JP",
];
const SIMPLIFIED_CHINESE: &[&str] = &[
    "PingFang SC",
    "Heiti SC",
    "STHeiti",
    "Songti SC",
    "Microsoft YaHei",
    "SimSun",
    "Noto Sans CJK SC",
    "Noto Sans SC",
];
const TRADITIONAL_CHINESE: &[&str] = &[
    "PingFang TC",
    "Heiti TC",
    "Songti TC",
    "Microsoft JhengHei",
    "MingLiU",
    "Noto Sans CJK TC",
    "Noto Sans TC",
];
const KOREAN: &[&str] = &[
    "Apple SD Gothic Neo",
    "Malgun Gothic",
    "Noto Sans CJK KR",
    "Noto Sans KR",
];
const OTHER: &[&str] = &[
    "Geeza Pro",
    "SF Arabic",
    "Arial Hebrew",
    "Kohinoor Devanagari",
    "Devanagari Sangam MN",
    "Thonburi",
    "Segoe UI",
    "Nirmala UI",
    "Leelawadee UI",
    "Arial Unicode MS",
    "Noto Sans",
    "Noto Sans Arabic",
    "Noto Naskh Arabic",
    "Noto Sans Hebrew",
    "Noto Sans Devanagari",
    "Noto Sans Thai",
    "DejaVu Sans",
    "Apple Symbols",
    "Segoe UI Symbol",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
];

/// The Chinese, Japanese and Korean family lists, the resume language's own first.
fn cjk_order(lang: &str) -> [&'static [&'static str]; 4] {
    let lower = lang.to_ascii_lowercase();
    let primary = lower.split(['-', '_']).next().unwrap_or_default();
    let traditional = ["hant", "tw", "hk", "mo"]
        .iter()
        .any(|part| lower.split(['-', '_']).skip(1).any(|p| p == *part));
    match primary {
        "ja" => [JAPANESE, SIMPLIFIED_CHINESE, TRADITIONAL_CHINESE, KOREAN],
        "ko" => [KOREAN, JAPANESE, SIMPLIFIED_CHINESE, TRADITIONAL_CHINESE],
        "zh" if traditional => [TRADITIONAL_CHINESE, SIMPLIFIED_CHINESE, JAPANESE, KOREAN],
        _ => [SIMPLIFIED_CHINESE, TRADITIONAL_CHINESE, JAPANESE, KOREAN],
    }
}

struct Finder {
    collection: Collection,
    sources: SourceCache,
    /// The answer for every character asked about: (character, language, weight, italic).
    chosen: HashMap<(char, String, u16, bool), Option<FontId>>,
    /// The faces already copied out, by file and index in the file.
    faces: HashMap<(u64, u32), FontId>,
}

impl Finder {
    fn new() -> Self {
        Self {
            collection: Collection::new(CollectionOptions {
                shared: false,
                system_fonts: true,
            }),
            sources: SourceCache::default(),
            chosen: HashMap::new(),
            faces: HashMap::new(),
        }
    }

    fn find(&mut self, ch: char, lang: &str, weight: u16, italic: bool) -> Option<FontId> {
        let key = (ch, lang.to_owned(), weight, italic);
        if let Some(found) = self.chosen.get(&key) {
            return *found;
        }
        let found = self.search(ch, lang, weight, italic);
        self.chosen.insert(key, found);
        found
    }

    fn search(&mut self, ch: char, lang: &str, weight: u16, italic: bool) -> Option<FontId> {
        let mut families: Vec<FamilyId> = Vec::new();
        if let Some(script) = script_of(ch) {
            let script = Script::from_bytes(script);
            families.extend(
                self.collection
                    .fallback_families(FallbackKey::from((script, lang))),
            );
        }
        for list in cjk_order(lang).into_iter().chain([OTHER]) {
            for name in list {
                if let Some(family) = self.collection.family_id(name) {
                    families.push(family);
                }
            }
        }
        let mut tried = Vec::new();
        for family in families {
            if tried.contains(&family) {
                continue;
            }
            tried.push(family);
            if let Some(found) = self.try_family(family, ch, weight, italic) {
                return Some(found);
            }
        }
        None
    }

    /// The face of `family` closest to the weight and slant, when it can print `ch`.
    fn try_family(
        &mut self,
        family: FamilyId,
        ch: char,
        weight: u16,
        italic: bool,
    ) -> Option<FontId> {
        let info = self.collection.family(family)?;
        let style = if italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        };
        let font = info
            .match_font(
                FontWidth::NORMAL,
                style,
                FontWeight::new(f32::from(weight)),
                false,
            )?
            .clone();
        let key = (font.source().id().to_u64(), font.index());
        let blob = font.load(Some(&mut self.sources))?;
        let face = FontRef::from_index(blob.data(), font.index()).ok()?;
        if !prints(&face, ch) {
            return None;
        }
        if let Some(id) = self.faces.get(&key) {
            return Some(*id);
        }
        let id = register(
            system_face_of(info.name(), &font),
            Arc::new(standalone(&face)),
        )?;
        self.faces.insert(key, id);
        Some(id)
    }
}

fn system_face_of(family: &str, font: &FontInfo) -> SystemFace {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "CSS weights are between 1 and 1000"
    )]
    let weight = font.weight().value().round().clamp(1.0, 1000.0) as u16;
    SystemFace {
        family: family.to_owned(),
        weight,
        italic: font.style() != FontStyle::Normal,
    }
}

/// Adds a face to the table of loaded faces and returns its id.
fn register(face: SystemFace, bytes: Arc<Vec<u8>>) -> Option<FontId> {
    let mut loaded = loaded().write().unwrap_or_else(PoisonError::into_inner);
    let id = FontId::system(loaded.len())?;
    loaded.push(Loaded { face, bytes });
    Some(id)
}

/// Whether `face` draws `ch` with an outline a PDF can embed and the page can paint.
fn prints(face: &FontRef<'_>, ch: char) -> bool {
    let has = |tag: &[u8; 4]| face.table_data(Tag::new(tag)).is_some();
    let outlines = has(b"glyf") || has(b"CFF ") || has(b"CFF2");
    let colour = has(b"sbix") || has(b"CBDT") || has(b"COLR") || has(b"SVG ");
    // Restricted license embedding: the PDF must not carry the font.
    let restricted = face.os2().is_ok_and(|os2| os2.fs_type() & 0xF == 2);
    if !outlines || colour || restricted {
        return false;
    }
    mapped_glyph(face, ch)
        .and_then(|glyph| face_outline(face, glyph))
        .is_some_and(|commands| !commands.is_empty())
}

/// The face as a font file of its own: the tables of `face` under a new table directory. A face
/// from a collection shares tables with its siblings; the copy holds only its own.
fn standalone(face: &FontRef<'_>) -> Vec<u8> {
    let mut tables: Vec<(Tag, u32, &[u8])> = face
        .table_directory
        .table_records()
        .iter()
        .filter_map(|record| {
            let data = face.table_data(record.tag())?;
            Some((record.tag(), record.checksum(), data.as_bytes()))
        })
        .collect();
    tables.sort_by_key(|(tag, _, _)| *tag);
    let count = u16::try_from(tables.len()).unwrap_or(u16::MAX);
    let tables = &tables[..usize::from(count)];
    // The binary search fields of the directory: the largest power of two not above `count`.
    let power = u16::try_from(count.checked_ilog2().unwrap_or(0)).unwrap_or(0);
    let search_range = (1u16 << power).saturating_mul(16);
    let header = 12 + 16 * tables.len();
    let mut out = Vec::with_capacity(header + tables.iter().map(|t| t.2.len() + 3).sum::<usize>());
    out.extend_from_slice(&face.table_directory.sfnt_version().to_be_bytes());
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&search_range.to_be_bytes());
    out.extend_from_slice(&power.to_be_bytes());
    out.extend_from_slice(&(count.saturating_mul(16) - search_range).to_be_bytes());
    let mut offset = header;
    for (tag, checksum, data) in tables {
        out.extend_from_slice(&tag.to_be_bytes());
        out.extend_from_slice(&checksum.to_be_bytes());
        out.extend_from_slice(&u32::try_from(offset).unwrap_or(u32::MAX).to_be_bytes());
        out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes());
        offset += data.len().next_multiple_of(4);
    }
    for (_, _, data) in tables {
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::bundled;

    #[test]
    fn a_face_copied_out_reads_like_the_original() {
        let original = FontRef::new(bundled(FontId::from_raw(0).unwrap()).unwrap().bytes).unwrap();
        let copy = standalone(&original);
        let copied = FontRef::new(&copy).unwrap();
        assert_eq!(mapped_glyph(&copied, 'A'), mapped_glyph(&original, 'A'));
        let glyph = mapped_glyph(&original, 'g').unwrap();
        assert_eq!(face_outline(&copied, glyph), face_outline(&original, glyph));
    }

    #[test]
    fn the_resume_language_puts_its_own_family_list_first() {
        assert_eq!(cjk_order("ja")[0], JAPANESE);
        assert_eq!(cjk_order("ko-KR")[0], KOREAN);
        assert_eq!(cjk_order("zh-Hant")[0], TRADITIONAL_CHINESE);
        assert_eq!(cjk_order("zh-TW")[0], TRADITIONAL_CHINESE);
        assert_eq!(cjk_order("zh")[0], SIMPLIFIED_CHINESE);
        assert_eq!(cjk_order("en")[0], SIMPLIFIED_CHINESE);
    }

    #[test]
    fn a_bundled_file_prints_its_letters_and_not_what_it_lacks() {
        let arimo = FontRef::new(bundled(FontId::from_raw(0).unwrap()).unwrap().bytes).unwrap();
        assert!(prints(&arimo, 'A'));
        assert!(!prints(&arimo, '日'));
    }
}
