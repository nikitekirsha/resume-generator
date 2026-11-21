//! Hand-built scene documents for the export tests.
//!
//! Text is shaped the simplest way that is still honest: one glyph per character through the
//! font's character map, advances from `hmtx`, optional letter spacing and optional `fi`/`fl`
//! ligature glyphs. `rg_layout` is not involved.

// Each test crate uses a different part of these helpers; the fixture is one long literal scene
// and the flags mirror the design features it switches.
#![allow(
    dead_code,
    clippy::too_many_lines,
    clippy::struct_excessive_bools,
    clippy::cast_precision_loss
)]

pub mod inspect;

use rg_fonts::FontId;
use rg_scene::item::{EllipseItem, LineItem, LinkItem, RectItem, TextRun};
use rg_scene::{
    Color, Document, Glyph, Item, ItemRef, Page, Point, Rect, Role, Size, Stroke, StructNode,
};
use skrifa::instance::{LocationRef, Size as FontSize};
use skrifa::{FontRef, MetadataProvider};

pub const ARIMO: u16 = 0;
pub const ARIMO_BOLD: u16 = 2;

pub fn font(raw: u16) -> FontId {
    FontId::from_raw(raw).expect("bundled font")
}

/// How a string is turned into glyphs.
#[derive(Clone, Copy, Default)]
pub struct Shaping {
    /// Extra advance after every glyph, in points.
    pub letter_spacing: f32,
    /// Use the single `fi` / `fl` glyphs where the text has those pairs.
    pub ligatures: bool,
}

pub fn shape(font_id: FontId, size: f32, x: f32, text: &str, shaping: Shaping) -> Vec<Glyph> {
    let data = rg_fonts::font(font_id).bytes;
    let face = FontRef::new(data).expect("font parses");
    let charmap = face.charmap();
    let metrics = face.glyph_metrics(FontSize::unscaled(), LocationRef::default());
    let units = f32::from(rg_fonts::units_per_em(font_id));
    let mut glyphs = Vec::new();
    let mut pen = x;
    let mut chars = text.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        let mut end = start + ch.len_utf8();
        let mut mapped = charmap.map(ch);
        if shaping.ligatures
            && let Some(&(next_start, next)) = chars.peek()
        {
            let ligature = match (ch, next) {
                ('f', 'i') => charmap.map('\u{FB01}'),
                ('f', 'l') => charmap.map('\u{FB02}'),
                _ => None,
            };
            if ligature.is_some() {
                mapped = ligature;
                end = next_start + next.len_utf8();
                chars.next();
            }
        }
        let id = mapped.unwrap_or_else(|| panic!("font has no glyph for {ch:?}"));
        let advance =
            metrics.advance_width(id).expect("advance") / units * size + shaping.letter_spacing;
        glyphs.push(Glyph {
            id: u16::try_from(id.to_u32()).expect("glyph id"),
            x: pen,
            dy: 0.0,
            advance,
            cluster: u32::try_from(start).unwrap()..u32::try_from(end).unwrap(),
        });
        pen += advance;
    }
    glyphs
}

/// A text run on a baseline.
pub fn run(
    font_id: u16,
    size: f32,
    color: Color,
    x: f32,
    baseline: f32,
    text: &str,
    shaping: Shaping,
) -> TextRun {
    let font_id = font(font_id);
    TextRun {
        font: font_id,
        size,
        color,
        origin: Point::new(x, baseline),
        ascent: size * 0.9,
        descent: size * 0.25,
        text: text.to_owned(),
        glyphs: shape(font_id, size, x, text, shaping),
        source: None,
    }
}

pub fn plain(font_id: u16, size: f32, color: Color, x: f32, baseline: f32, text: &str) -> TextRun {
    run(font_id, size, color, x, baseline, text, Shaping::default())
}

/// Things a page can hold: items and, for convenience, bare text runs.
pub trait IntoItem {
    fn into_item(self) -> Item;
}

impl IntoItem for Item {
    fn into_item(self) -> Item {
        self
    }
}

impl IntoItem for TextRun {
    fn into_item(self) -> Item {
        Item::Text(self)
    }
}

/// Collects the items of one page and returns their references, so structure nodes can name them.
pub struct PageBuilder {
    items: Vec<Item>,
}

impl PageBuilder {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn add(&mut self, item: impl IntoItem) -> ItemRef {
        self.items.push(item.into_item());
        ItemRef {
            page: 0,
            item: u32::try_from(self.items.len() - 1).unwrap(),
        }
    }

    pub fn finish(self) -> Page {
        Page {
            size: Size::A4,
            items: self.items,
        }
    }
}

/// A node that shows `content` and then the `children` nodes.
pub fn node(role: Role, content: &[ItemRef], children: Vec<StructNode>) -> StructNode {
    let mut node = StructNode::with_items(role, content.iter().copied());
    for child in children {
        node.push_node(child);
    }
    node
}

pub fn rect(x: f32, y: f32, w: f32, h: f32, fill: Color) -> Item {
    Item::Rect(RectItem {
        rect: Rect::new(x, y, w, h),
        radius: 0.0,
        fill: Some(fill),
        stroke: None,
    })
}

pub fn line(from: Point, to: Point, width: f32, color: Color) -> Item {
    Item::Line(LineItem {
        from,
        to,
        stroke: Stroke::solid(width, color),
    })
}

pub fn dot(x: f32, y: f32, d: f32, color: Color) -> Item {
    Item::Ellipse(EllipseItem {
        rect: Rect::new(x, y, d, d),
        fill: Some(color),
        stroke: None,
    })
}

pub fn link(rect: Rect, url: &str) -> Item {
    Item::Link(LinkItem {
        rect,
        url: url.to_owned(),
    })
}

/// Everything about the person that the extraction checks look for.
pub struct Expected {
    pub name: &'static str,
    pub email: &'static str,
    pub phone: &'static str,
    pub linkedin: &'static str,
    pub headings: Vec<&'static str>,
    /// Entry titles in order, each with its dates.
    pub entries: Vec<(&'static str, &'static str)>,
}

impl Expected {
    /// The expectations as the JSON file `tools/ats-check/check.py` reads.
    pub fn to_json(&self) -> String {
        let order = [
            self.headings[0],
            self.headings[1],
            self.entries[0].0,
            self.entries[1].0,
            self.headings[2],
        ];
        serde_json::to_string_pretty(&serde_json::json!({
            "name": self.name,
            "email": self.email,
            "phone": self.phone,
            "linkedin": self.linkedin,
            "headings": self.headings,
            "entries": self
                .entries
                .iter()
                .map(|(title, dates)| serde_json::json!({"title": title, "dates": dates}))
                .collect::<Vec<_>>(),
            "order": order,
        }))
        .expect("JSON")
    }
}

/// The design features that put text extraction at risk. Each one is off in the plain baseline.
#[derive(Clone, Copy, Default)]
pub struct Features {
    /// Headings are uppercase with 0.08 em of letter spacing, the design's maximum.
    pub letter_spaced_headings: bool,
    /// The contacts share one line, separated by a decorative "  ·  " run.
    pub separated_contacts: bool,
    /// Dates are in a column left of the title, on the line below it, and come after the title
    /// in the structure.
    pub dates_left: bool,
    /// The header is white text on a dark filled rectangle.
    pub dark_header: bool,
    /// Entries have vector dots on a vertical rail.
    pub timeline: bool,
}

impl Features {
    pub fn all() -> Self {
        Self {
            letter_spaced_headings: true,
            separated_contacts: true,
            dates_left: true,
            dark_header: true,
            timeline: true,
        }
    }
}

/// Size of the uppercase headings, in points.
const HEADING_SIZE: f32 = 11.6;

/// The fixture with every risky feature on.
pub fn risky_resume() -> (Document, Expected) {
    resume(Features::all())
}

/// A one-page resume (name, contacts, summary, two entries with bullets, skills) built by hand.
pub fn resume(features: Features) -> (Document, Expected) {
    let ink = Color::rgb(0x1F, 0x29, 0x37);
    let muted = Color::rgb(0x4B, 0x55, 0x63);
    let accent = Color::rgb(0x17, 0x6B, 0x73);
    let dark = Color::rgb(0x11, 0x18, 0x27);
    let header_ink = if features.dark_header {
        Color::WHITE
    } else {
        ink
    };
    let mut page = PageBuilder::new();
    let spacing = if features.letter_spaced_headings {
        Shaping {
            letter_spacing: 0.08 * HEADING_SIZE,
            ligatures: false,
        }
    } else {
        Shaping::default()
    };
    let ligatures = Shaping {
        letter_spacing: 0.0,
        ligatures: true,
    };

    let mut header_nodes = Vec::new();
    if features.dark_header {
        let fill = page.add(rect(0.0, 0.0, 595.276, 118.0, dark));
        header_nodes.push(node(Role::Artifact, &[fill], vec![]));
    }
    let name = page.add(plain(
        ARIMO_BOLD,
        26.0,
        header_ink,
        40.0,
        54.0,
        "Alex Morgan",
    ));
    let headline = page.add(plain(
        ARIMO,
        13.0,
        header_ink,
        40.0,
        76.0,
        "Senior Data Engineer",
    ));
    header_nodes.push(node(Role::H1, &[name], vec![]));
    header_nodes.push(node(Role::P, &[headline], vec![]));

    let contacts = [
        "Berlin, Germany",
        "alex.morgan@example.com",
        "+49 151 2345 6789",
    ];
    if features.separated_contacts {
        let mut contact_nodes = Vec::new();
        let mut x = 40.0;
        for (index, text) in contacts.iter().enumerate() {
            if index > 0 {
                let separator = plain(ARIMO, 10.0, header_ink, x, 100.0, "  ·  ");
                x += separator.width();
                let separator = page.add(separator);
                contact_nodes.push(node(Role::Artifact, &[separator], vec![]));
            }
            let contact = plain(ARIMO, 10.0, header_ink, x, 100.0, text);
            x += contact.width();
            let contact = page.add(contact);
            contact_nodes.push(node(Role::Span, &[contact], vec![]));
        }
        header_nodes.push(node(Role::P, &[], contact_nodes));
    } else {
        for (index, text) in contacts.iter().enumerate() {
            let baseline = 92.0 + 13.0 * index as f32;
            let contact = page.add(plain(ARIMO, 10.0, header_ink, 40.0, baseline, text));
            header_nodes.push(node(Role::P, &[contact], vec![]));
        }
    }
    let linkedin_run = plain(ARIMO, 10.0, ink, 40.0, 140.0, "linkedin.com/in/alexmorgan");
    let linkedin_rect = linkedin_run.bounds();
    let linkedin = page.add(linkedin_run);
    let linkedin_link = page.add(link(linkedin_rect, "https://linkedin.com/in/alexmorgan"));
    header_nodes.push(node(Role::P, &[linkedin, linkedin_link], vec![]));

    let mut sections = vec![node(Role::Section, &[], header_nodes)];
    let mut baseline = 175.0;
    let heading = page.add(run(
        ARIMO_BOLD,
        HEADING_SIZE,
        accent,
        40.0,
        baseline,
        "SUMMARY",
        spacing,
    ));
    baseline += 22.0;
    let summary = page.add(run(
        ARIMO,
        10.0,
        ink,
        40.0,
        baseline,
        "Data engineer who owns financial reporting pipelines and certificate workflow tools.",
        ligatures,
    ));
    sections.push(node(
        Role::Section,
        &[],
        vec![
            node(Role::H2, &[heading], vec![]),
            node(Role::P, &[summary], vec![]),
        ],
    ));
    baseline += 34.0;

    let heading = page.add(run(
        ARIMO_BOLD,
        HEADING_SIZE,
        accent,
        40.0,
        baseline,
        "EXPERIENCE",
        spacing,
    ));
    let mut children = vec![node(Role::H2, &[heading], vec![])];
    baseline += 24.0;
    let rail_top = baseline - 10.0;
    let entries = [
        (
            "Senior Data Engineer, Northwind Logistics",
            "Mar 2021 - Present",
            "Designed the shipment-tracking warehouse used by operations and billing.",
        ),
        (
            "Data Engineer, Contoso Health",
            "Jan 2018 - Feb 2021",
            "Moved 40 nightly jobs to dbt with data contracts; late-data incidents fell by 70%.",
        ),
    ];
    let mut decoration = Vec::new();
    let (title_x, dates_x) = if features.dates_left {
        (160.0, 40.0)
    } else {
        (40.0, 440.0)
    };
    for (title, dates, bullet) in entries {
        if features.timeline {
            decoration.push(page.add(dot(138.0, baseline - 8.0, 6.0, accent)));
        }
        // With dates on the left they are on the line below the title, in the left column, and
        // the title line has nothing before it.
        let title_ref = page.add(plain(ARIMO_BOLD, 10.5, ink, title_x, baseline, title));
        let dates_baseline = if features.dates_left {
            baseline + 16.0
        } else {
            baseline
        };
        let dates_ref = page.add(plain(ARIMO, 9.5, muted, dates_x, dates_baseline, dates));
        let bullet_dot = page.add(plain(ARIMO, 10.0, ink, title_x, baseline + 16.0, "•"));
        let bullet_ref = page.add(run(
            ARIMO,
            10.0,
            ink,
            title_x + 12.0,
            baseline + 16.0,
            bullet,
            ligatures,
        ));
        children.push(node(
            Role::Section,
            &[],
            vec![
                node(
                    Role::H3,
                    &[title_ref],
                    vec![node(Role::Span, &[dates_ref], vec![])],
                ),
                node(
                    Role::List,
                    &[],
                    vec![node(
                        Role::ListItem,
                        &[],
                        vec![
                            node(Role::Label, &[bullet_dot], vec![]),
                            node(Role::ListBody, &[bullet_ref], vec![]),
                        ],
                    )],
                ),
            ],
        ));
        baseline += 52.0;
    }
    if features.timeline {
        decoration.push(page.add(line(
            Point::new(141.0, rail_top),
            Point::new(141.0, baseline - 40.0),
            1.0,
            accent,
        )));
        children.push(node(Role::Artifact, &decoration, vec![]));
    }
    sections.push(node(Role::Section, &[], children));

    let heading = page.add(run(
        ARIMO_BOLD,
        HEADING_SIZE,
        accent,
        40.0,
        baseline,
        "SKILLS",
        spacing,
    ));
    baseline += 20.0;
    let skills = page.add(plain(
        ARIMO,
        10.0,
        ink,
        40.0,
        baseline,
        "Languages: Python, SQL, Scala, Go",
    ));
    sections.push(node(
        Role::Section,
        &[],
        vec![
            node(Role::H2, &[heading], vec![]),
            node(Role::P, &[skills], vec![]),
        ],
    ));

    let document = Document {
        pages: vec![page.finish()],
        structure: node(Role::Document, &[], sections),
        lang: "en".to_owned(),
        title: "Alex Morgan - Senior Data Engineer".to_owned(),
        author: "Alex Morgan".to_owned(),
    };
    rg_scene::validate(&document).expect("the fixture is a valid scene");
    let expected = Expected {
        name: "Alex Morgan",
        email: "alex.morgan@example.com",
        phone: "+49 151 2345 6789",
        linkedin: "linkedin.com/in/alexmorgan",
        headings: vec!["SUMMARY", "EXPERIENCE", "SKILLS"],
        entries: vec![
            (
                "Senior Data Engineer, Northwind Logistics",
                "Mar 2021 - Present",
            ),
            ("Data Engineer, Contoso Health", "Jan 2018 - Feb 2021"),
        ],
    };
    (document, expected)
}
