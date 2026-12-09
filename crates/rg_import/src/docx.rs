//! Reading a Word document: paragraphs of `word/document.xml` with the style of each.
//!
//! Heading styles (`Heading 1`, `Title`, `Überschrift`, `Заголовок`, and custom styles based on
//! them) and list styles or numbering give a line its hint; the size and weight of the runs give
//! the name its rank. A tab is a wide gap, a line break starts a new line, empty paragraphs are
//! blank lines.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use zip::ZipArchive;

use crate::error::ImportError;
use crate::line::{Hint, Line, normalize_gaps};
use crate::parse::vocab::heading_kind;

#[allow(clippy::needless_pass_by_value)] // used as a `map_err` callback
fn invalid(message: impl ToString) -> ImportError {
    ImportError::InvalidDocx(message.to_string())
}

/// The most a part of the document may unpack to. The text and styles of a resume are a few
/// hundred kilobytes; more is a damaged or hostile file.
const MAX_PART_BYTES: u64 = 32 * 1024 * 1024;

fn read_part(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    name: &str,
) -> Result<Option<Vec<u8>>, ImportError> {
    read_part_within(archive, name, MAX_PART_BYTES)
}

/// [`read_part`], refusing a part that unpacks to more than `limit` bytes.
fn read_part_within(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    name: &str,
    limit: u64,
) -> Result<Option<Vec<u8>>, ImportError> {
    match archive.by_name(name) {
        Ok(file) => {
            let mut bytes = Vec::new();
            file.take(limit.saturating_add(1))
                .read_to_end(&mut bytes)
                .map_err(invalid)?;
            if bytes.len() as u64 > limit {
                return Err(invalid(format!("{name} is too large")));
            }
            Ok(Some(bytes))
        }
        Err(zip::result::ZipError::FileNotFound) => Ok(None),
        Err(e) => Err(invalid(e)),
    }
}

fn attribute(element: &BytesStart<'_>, local: &[u8]) -> Option<String> {
    element
        .attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == local)
        .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok())
        .map(std::borrow::Cow::into_owned)
}

/// A paragraph style: its name and the style it is based on.
#[derive(Debug, Default, Clone)]
struct Style {
    name: String,
    based_on: Option<String>,
}

fn read_styles(xml: &[u8]) -> HashMap<String, Style> {
    let mut styles = HashMap::new();
    let mut reader = Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut current: Option<(String, Style)> = None;
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e) | Event::Empty(e)) => match e.local_name().as_ref() {
                b"style" => {
                    if let Some(id) = attribute(&e, b"styleId") {
                        current = Some((id, Style::default()));
                    }
                }
                b"name" => {
                    if let (Some((_, style)), Some(name)) =
                        (current.as_mut(), attribute(&e, b"val"))
                    {
                        style.name = name;
                    }
                }
                b"basedOn" => {
                    if let Some((_, style)) = current.as_mut() {
                        style.based_on = attribute(&e, b"val");
                    }
                }
                _ => {}
            },
            Ok(Event::End(e)) if e.local_name().as_ref() == b"style" => {
                if let Some((id, style)) = current.take() {
                    styles.insert(id, style);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    styles
}

/// What a paragraph style means for the importer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StyleRole {
    Plain,
    Title,
    Heading(u8),
    List,
}

fn style_role(styles: &HashMap<String, Style>, id: &str) -> StyleRole {
    let mut current = Some(id.to_owned());
    for _ in 0..8 {
        let Some(key) = current else { break };
        let style = styles.get(&key);
        let name = style
            .map_or(key.as_str(), |s| s.name.as_str())
            .to_lowercase();
        let compact: String = name.chars().filter(|c| !c.is_whitespace()).collect();
        for prefix in ["heading", "überschrift", "заголовок", "titre"] {
            if let Some(level) = compact.strip_prefix(prefix) {
                return StyleRole::Heading(level.parse().unwrap_or(1));
            }
        }
        if matches!(compact.as_str(), "title" | "titel" | "заголовок") {
            return StyleRole::Title;
        }
        if compact.contains("list") || compact.contains("liste") || compact.contains("абзацсписка")
        {
            return StyleRole::List;
        }
        current = style.and_then(|s| s.based_on.clone());
    }
    StyleRole::Plain
}

/// A paragraph as read, before levels are decided.
struct Paragraph {
    /// Text segments; a line break starts a new one.
    lines: Vec<String>,
    role: StyleRole,
    numbered: bool,
    size: f32,
    bold: bool,
}

#[derive(Default)]
struct RunState {
    bold: bool,
    size: f32,
}

#[allow(clippy::too_many_lines)] // one pass over the XML events, one arm per element
fn read_paragraphs(
    xml: &[u8],
    styles: &HashMap<String, Style>,
) -> Result<Vec<Paragraph>, ImportError> {
    let mut reader = Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut paragraphs = Vec::new();
    let mut current: Option<Paragraph> = None;
    let mut in_text = false;
    let mut in_run_properties = false;
    let mut run = RunState::default();
    let mut bold_chars = 0usize;
    let mut chars = 0usize;
    loop {
        match reader.read_event_into(&mut buf).map_err(invalid)? {
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                b"p" => {
                    current = Some(Paragraph {
                        lines: vec![String::new()],
                        role: StyleRole::Plain,
                        numbered: false,
                        size: 0.0,
                        bold: false,
                    });
                    bold_chars = 0;
                    chars = 0;
                }
                b"pStyle" => {
                    if let (Some(p), Some(id)) = (current.as_mut(), attribute(&e, b"val")) {
                        p.role = style_role(styles, &id);
                    }
                }
                b"numPr" => {
                    if let Some(p) = current.as_mut() {
                        p.numbered = true;
                    }
                }
                b"numId" => {
                    // numId 0 switches numbering off.
                    if attribute(&e, b"val").as_deref() == Some("0")
                        && let Some(p) = current.as_mut()
                    {
                        p.numbered = false;
                    }
                }
                b"r" => run = RunState::default(),
                b"rPr" => in_run_properties = true,
                b"b" if in_run_properties => {
                    run.bold = !matches!(attribute(&e, b"val").as_deref(), Some("0" | "false"));
                }
                b"sz" if in_run_properties => {
                    run.size = attribute(&e, b"val")
                        .and_then(|v| v.parse::<f32>().ok())
                        .map_or(0.0, |half| half / 2.0);
                }
                b"t" => in_text = true,
                b"tab" => {
                    if let Some(line) = current.as_mut().and_then(|p| p.lines.last_mut()) {
                        line.push('\t');
                    }
                }
                b"br" | b"cr" => {
                    if let Some(p) = current.as_mut() {
                        p.lines.push(String::new());
                    }
                }
                _ => {}
            },
            Event::Text(t) if in_text => {
                if let (Some(p), Ok(text)) = (current.as_mut(), t.decode()) {
                    if let Some(line) = p.lines.last_mut() {
                        line.push_str(&text);
                    }
                    let count = text.chars().filter(|c| !c.is_whitespace()).count();
                    chars += count;
                    if run.bold {
                        bold_chars += count;
                    }
                    p.size = p.size.max(run.size);
                }
            }
            Event::GeneralRef(r) if in_text => {
                let resolved = match r.resolve_char_ref() {
                    Ok(Some(c)) => Some(c),
                    _ => match r.decode().as_deref() {
                        Ok("amp") => Some('&'),
                        Ok("lt") => Some('<'),
                        Ok("gt") => Some('>'),
                        Ok("quot") => Some('"'),
                        Ok("apos") => Some('\''),
                        _ => None,
                    },
                };
                if let (Some(c), Some(line)) =
                    (resolved, current.as_mut().and_then(|p| p.lines.last_mut()))
                {
                    line.push(c);
                }
            }
            Event::End(e) => match e.local_name().as_ref() {
                b"t" => in_text = false,
                b"rPr" => in_run_properties = false,
                b"p" => {
                    if let Some(mut p) = current.take() {
                        p.bold = chars > 0 && bold_chars * 10 >= chars * 6;
                        paragraphs.push(p);
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(paragraphs)
}

/// The heading level whose paragraphs are the sections: the level with the most known section
/// headings, else the first level after a lone top-level title (the name).
fn section_level(paragraphs: &[Paragraph]) -> Option<u8> {
    let mut known: HashMap<u8, usize> = HashMap::new();
    let mut all: HashMap<u8, usize> = HashMap::new();
    for p in paragraphs {
        if let StyleRole::Heading(level) = p.role {
            *all.entry(level).or_default() += 1;
            if p.lines.iter().any(|l| heading_kind(l).is_some()) {
                *known.entry(level).or_default() += 1;
            }
        }
    }
    if let Some((level, _)) = known
        .into_iter()
        .max_by_key(|(level, n)| (*n, std::cmp::Reverse(*level)))
    {
        return Some(level);
    }
    let mut levels: Vec<(u8, usize)> = all.into_iter().collect();
    levels.sort_unstable();
    match levels.as_slice() {
        [(_, 1), (next, _), ..] => Some(*next),
        [(first, _), ..] => Some(*first),
        [] => None,
    }
}

/// Reads the paragraphs of a `.docx` into lines.
pub(crate) fn read(bytes: &[u8]) -> Result<Vec<Line>, ImportError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;
    let document = read_part(&mut archive, "word/document.xml")?
        .ok_or_else(|| invalid("word/document.xml is missing"))?;
    let styles =
        read_part(&mut archive, "word/styles.xml")?.map_or_default(|xml| read_styles(&xml));
    let paragraphs = read_paragraphs(&document, &styles)?;
    let level = section_level(&paragraphs);
    let mut lines = Vec::new();
    let mut blank = false;
    for paragraph in paragraphs {
        let hint = match paragraph.role {
            StyleRole::Title => Hint::Title,
            StyleRole::Heading(l) if Some(l) == level => Hint::Heading,
            StyleRole::List => Hint::Bullet,
            _ if paragraph.numbered => Hint::Bullet,
            _ => Hint::None,
        };
        let mut first = true;
        for text in &paragraph.lines {
            let text = normalize_gaps(text.replace('\u{a0}', " ").trim());
            if text.is_empty() {
                blank = true;
                continue;
            }
            lines.push(Line {
                text,
                size: paragraph.size,
                bold: paragraph.bold,
                blank_before: blank,
                hint: if first { hint } else { Hint::None },
                ..Line::default()
            });
            blank = false;
            first = false;
        }
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    fn archive_with(name: &str, bytes: &[u8]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(name, options).unwrap();
        zip.write_all(bytes).unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn a_part_that_unpacks_past_the_limit_is_refused() {
        let bytes = archive_with("word/document.xml", &vec![b' '; 64 * 1024]);
        let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap();
        assert!(matches!(
            read_part_within(&mut archive, "word/document.xml", 4096),
            Err(ImportError::InvalidDocx(_))
        ));
        let small = read_part_within(&mut archive, "word/document.xml", 64 * 1024).unwrap();
        assert_eq!(small.map(|part| part.len()), Some(64 * 1024));
    }
}
