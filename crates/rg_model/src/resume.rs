//! The resume document.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::field::{FieldKind, FieldRef};
use crate::id::NodeId;
use crate::lang::{LangTag, Languages};
use crate::node::NodeKind;
use crate::section::{Section, SectionBody};
use crate::text::Text;
use crate::version::Version;

/// Version of the file format written by this crate.
pub const SCHEMA_VERSION: u32 = 1;

/// Whether `name` can be a file inside an asset folder: not empty, not `.` or `..`, and without
/// path separators or control characters.
pub fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name
            .chars()
            .any(|c| matches!(c, '/' | '\\') || c.is_control())
}

/// Whether `name` is the name of a stored photo: `photo-` followed by eight lowercase hex digits
/// (the start of a hash of the file) and `.jpg`. Names of other assets, such as a kept
/// original, are not.
pub fn is_photo_file_name(name: &str) -> bool {
    name.strip_prefix(PHOTO_FILE_PREFIX)
        .and_then(|rest| rest.strip_suffix(PHOTO_FILE_SUFFIX))
        .is_some_and(|hash| {
            hash.len() == 8
                && hash
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
}

/// The name of a stored photo whose hash starts with `hash` (eight lowercase hex digits):
/// `photo-<hash>.jpg`.
pub fn photo_file_name(hash: &str) -> String {
    format!("{PHOTO_FILE_PREFIX}{hash}{PHOTO_FILE_SUFFIX}")
}

const PHOTO_FILE_PREFIX: &str = "photo-";
const PHOTO_FILE_SUFFIX: &str = ".jpg";

/// The member of `header.photo` that carries the picture itself, base64 encoded, in a JSON copy
/// of a resume. Stored resume files never have it: the picture is a file of its own.
pub const PHOTO_DATA_FIELD: &str = "data";

/// Takes the picture a JSON copy embeds (`header.photo.data`) out of the JSON value of a resume,
/// leaving the reference to the file. `None` when there is none.
pub fn take_photo_data(value: &mut serde_json::Value) -> Option<serde_json::Value> {
    value
        .get_mut("header")?
        .get_mut("photo")?
        .as_object_mut()?
        .remove(PHOTO_DATA_FIELD)
}

/// Puts a picture (base64) into the JSON value of a resume as `header.photo.data`, next to the
/// reference to its file. Returns `false`, changing nothing, when the resume has no photo.
pub fn embed_photo_data(value: &mut serde_json::Value, base64: String) -> bool {
    let Some(photo) = value
        .get_mut("header")
        .and_then(|header| header.get_mut("photo"))
        .and_then(serde_json::Value::as_object_mut)
    else {
        return false;
    };
    photo.insert(
        PHOTO_DATA_FIELD.to_owned(),
        serde_json::Value::String(base64),
    );
    true
}

/// Image formats a photo can be stored in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhotoType {
    /// `image/jpeg`.
    Jpeg,
    /// `image/png`.
    Png,
    /// `image/webp`.
    Webp,
}

/// The portrait. The image is a file in the resume's asset folder, not part of the JSON: a
/// square JPEG named after its content (see [`photo_file_name`]). A JSON copy embeds the file
/// (see [`PHOTO_DATA_FIELD`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Photo {
    /// Name of the file inside the resume's asset folder (`photo.jpg`); a plain name without
    /// path separators.
    pub file: String,
    /// Format of the image.
    pub media_type: PhotoType,
}

/// Kinds of file a resume can be imported from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// A PDF with a text layer.
    Pdf,
    /// A Word document.
    Docx,
    /// Pasted or dropped plain text.
    Text,
    /// A JSON backup.
    Json,
}

/// The original file a resume was imported from, kept next to it when the user asks for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceFile {
    /// Name of the file inside the resume's asset folder (`original.pdf`); a plain name without
    /// path separators.
    pub file: String,
    /// What the file is.
    pub kind: SourceKind,
}

/// Name, headline and photo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    /// Name of the person.
    pub name: Text,
    /// Headline under the name; a version may override it.
    pub headline: Text,
    /// Portrait.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<Photo>,
}

/// What a link contact points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    /// `LinkedIn` profile.
    #[serde(rename = "linkedin")]
    LinkedIn,
    /// `GitHub` profile.
    #[serde(rename = "github")]
    GitHub,
    /// Personal website.
    Website,
    /// Any other link.
    Other,
}

impl LinkKind {
    /// The kind of a link from its address: a `LinkedIn` or a `GitHub` profile, else a website.
    pub fn of_url(url: &str) -> Self {
        let lower = url.to_lowercase();
        let host = lower
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_start_matches("www.");
        if host.starts_with("linkedin.") {
            Self::LinkedIn
        } else if host.starts_with("github.") {
            Self::GitHub
        } else {
            Self::Website
        }
    }
}

/// A way to reach the person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Contact {
    /// City, country.
    Location {
        /// Id.
        id: NodeId,
        /// The place, localized.
        text: Text,
    },
    /// An email address.
    Email {
        /// Id.
        id: NodeId,
        /// The address.
        address: String,
    },
    /// A phone number.
    Phone {
        /// Id.
        id: NodeId,
        /// Number in E.164 form (`+4915123456789`).
        number: String,
        /// ISO 3166 region the number is formatted for, for example `DE`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        region: Option<String>,
    },
    /// A link.
    Link {
        /// Id.
        id: NodeId,
        /// What the link is.
        kind: LinkKind,
        /// The URL as the person typed it.
        url: String,
    },
}

impl Contact {
    /// The id of the contact.
    pub fn id(&self) -> &NodeId {
        match self {
            Self::Location { id, .. }
            | Self::Email { id, .. }
            | Self::Phone { id, .. }
            | Self::Link { id, .. } => id,
        }
    }
}

/// One resume: the person's facts, every version of it, in every language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resume {
    /// Format version of the file; starts at 1.
    pub schema_version: u32,
    /// Id.
    pub id: NodeId,
    /// Title in the library, for example "Data engineer".
    pub name: String,
    /// Language configuration.
    pub languages: Languages,
    /// Name, headline, photo.
    pub header: Header,
    /// Contacts in print order.
    pub contacts: Vec<Contact>,
    /// Sections in print order, shared by all versions.
    pub sections: Vec<Section>,
    /// Versions in the order of the outline.
    pub versions: Vec<Version>,
    /// The kept original of an import, if the user chose to keep it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceFile>,
    /// When the resume was created.
    pub created: Timestamp,
    /// When the resume was last changed. Ops do not touch it; the store stamps saves.
    pub modified: Timestamp,
}

impl Resume {
    /// An empty resume in one language, without versions.
    pub fn new(id: NodeId, name: &str, primary: LangTag, now: Timestamp) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            id,
            name: name.to_owned(),
            languages: Languages::new(primary),
            header: Header::default(),
            contacts: Vec::new(),
            sections: Vec::new(),
            versions: Vec::new(),
            source: None,
            created: now,
            modified: now,
        }
    }

    /// Pretty JSON with keys in declaration order, so files diff cleanly.
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// The text of a JSON copy: [`Resume::to_json_pretty`], with the photo's picture (base64)
    /// in `header.photo.data` when the resume has a photo and `photo_data` is given. Keys keep
    /// the order of the stored file.
    pub fn to_json_copy_pretty(
        &self,
        photo_data: Option<&str>,
    ) -> Result<String, serde_json::Error> {
        // `media_type` is the photo's last member and no other record has one: the picture
        // goes on the line after it, at its indentation.
        const LAST: &str = "\"media_type\": ";
        let json = self.to_json_pretty()?;
        let Some(data) = photo_data.filter(|_| self.header.photo.is_some()) else {
            return Ok(json);
        };
        let member = serde_json::to_string(&serde_json::Value::String(data.to_owned()))?;
        if let Some(at) = json.find(LAST)
            && !json[at + LAST.len()..].contains(LAST)
            && let Some(line_end) = json[at..].find('\n').map(|end| at + end)
        {
            let line_start = json[..at].rfind('\n').map_or(0, |start| start + 1);
            let indent = &json[line_start..at];
            return Ok(format!(
                "{},\n{indent}\"{PHOTO_DATA_FIELD}\": {member}{}",
                &json[..line_end],
                &json[line_end..]
            ));
        }
        let mut value = serde_json::to_value(self)?;
        embed_photo_data(&mut value, data.to_owned());
        serde_json::to_string_pretty(&value)
    }

    /// The version with this id.
    pub fn version(&self, id: &NodeId) -> Option<&Version> {
        self.versions.iter().find(|v| &v.id == id)
    }

    /// Every id stored in the document (the resume, contacts, sections and their content,
    /// versions) with its kind, in document order. The header and the contact block have fixed
    /// ids and are not listed.
    pub fn nodes(&self) -> Vec<(NodeId, NodeKind)> {
        let mut out = vec![(self.id.clone(), NodeKind::Resume)];
        out.extend(
            self.contacts
                .iter()
                .map(|c| (c.id().clone(), NodeKind::Contact)),
        );
        for section in &self.sections {
            out.push((section.id.clone(), NodeKind::Section));
            match &section.body {
                SectionBody::Prose(_) => {}
                SectionBody::Entries(entries) => {
                    for entry in entries {
                        out.push((entry.id.clone(), NodeKind::Entry));
                        out.extend(
                            entry
                                .bullets
                                .iter()
                                .map(|b| (b.id.clone(), NodeKind::Bullet)),
                        );
                        out.extend(
                            entry
                                .keywords
                                .iter()
                                .map(|k| (k.id.clone(), NodeKind::Keyword)),
                        );
                    }
                }
                SectionBody::SkillGroups(groups) => {
                    for group in groups {
                        out.push((group.id.clone(), NodeKind::SkillGroup));
                        out.extend(group.skills.iter().map(|s| (s.id.clone(), NodeKind::Skill)));
                    }
                }
                SectionBody::Languages(items) => {
                    out.extend(items.iter().map(|i| (i.id.clone(), NodeKind::LanguageItem)));
                }
                SectionBody::Items(items) => {
                    out.extend(items.iter().map(|i| (i.id.clone(), NodeKind::Item)));
                }
            }
        }
        out.extend(
            self.versions
                .iter()
                .map(|v| (v.id.clone(), NodeKind::Version)),
        );
        out
    }

    /// Every shared text that exists, with its address, in document order. Optional texts that
    /// are unset (a default section title) are not listed.
    pub fn texts(&self) -> Vec<(FieldRef, &Text)> {
        let mut out = Vec::new();
        self.collect_texts(&mut out);
        out
    }

    fn collect_texts<'a>(&'a self, out: &mut Vec<(FieldRef, &'a Text)>) {
        let mut add = |node: &NodeId, field, text: &'a Text| {
            out.push((FieldRef::new(node.clone(), field), text));
        };
        add(&NodeId::header(), FieldKind::Name, &self.header.name);
        add(
            &NodeId::header(),
            FieldKind::Headline,
            &self.header.headline,
        );
        for contact in &self.contacts {
            if let Contact::Location { id, text } = contact {
                add(id, FieldKind::Location, text);
            }
        }
        for section in &self.sections {
            let id = &section.id;
            if let Some(title) = &section.title {
                add(id, FieldKind::SectionTitle, title);
            }
            if let Some(label) = &section.settings.keywords_label {
                add(id, FieldKind::KeywordsLabel, label);
            }
            match &section.body {
                SectionBody::Prose(text) => add(id, FieldKind::Prose, text),
                SectionBody::Entries(entries) => {
                    for e in entries {
                        add(&e.id, FieldKind::Title, &e.title);
                        add(&e.id, FieldKind::Organization, &e.organization);
                        add(&e.id, FieldKind::Place, &e.place);
                        add(&e.id, FieldKind::Description, &e.description);
                        for b in &e.bullets {
                            add(&b.id, FieldKind::Bullet, &b.text);
                        }
                        for k in &e.keywords {
                            add(&k.id, FieldKind::Keyword, &k.text);
                        }
                    }
                }
                SectionBody::SkillGroups(groups) => {
                    for g in groups {
                        add(&g.id, FieldKind::GroupLabel, &g.label);
                        for s in &g.skills {
                            add(&s.id, FieldKind::Skill, &s.name);
                        }
                    }
                }
                SectionBody::Languages(items) => {
                    for i in items {
                        add(&i.id, FieldKind::Language, &i.language);
                        add(&i.id, FieldKind::Level, &i.level);
                    }
                }
                SectionBody::Items(items) => {
                    for i in items {
                        add(&i.id, FieldKind::Item, &i.text);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::testing::fixture;

    #[test]
    fn a_document_survives_a_json_round_trip() {
        let resume = fixture();
        let json = resume.to_json_pretty().unwrap();
        let read: Resume = serde_json::from_str(&json).unwrap();
        assert_eq!(read, resume);
        assert_eq!(read.to_json_pretty().unwrap(), json);
    }

    #[test]
    fn json_is_pretty_with_keys_in_a_stable_order() {
        let json = fixture().to_json_pretty().unwrap();
        let keys = [
            "schema_version",
            "id",
            "name",
            "languages",
            "header",
            "contacts",
            "sections",
            "versions",
            "created",
            "modified",
        ];
        let positions: Vec<_> = keys
            .iter()
            .map(|k| json.find(&format!("\n  \"{k}\":")).unwrap())
            .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{positions:?}");
        assert!(json.starts_with("{\n  \"schema_version\": 1,\n"));
    }

    #[test]
    fn overrides_are_written_with_field_refs_as_keys_and_contacts_are_tagged() {
        let value = serde_json::to_value(fixture()).unwrap();
        let overrides = value["versions"][1]["overrides"].as_object().unwrap();
        assert!(overrides.contains_key("header.headline"));
        assert_eq!(value["contacts"][3]["type"], "link");
        assert_eq!(value["contacts"][3]["kind"], "linkedin");
        assert_eq!(value["sections"][0]["body"]["type"], "prose");
        assert_eq!(value["created"], "2026-11-01T09:00:00Z");
    }

    #[test]
    fn unknown_fields_are_rejected_at_the_top_level_and_in_nested_records() {
        let mut value = serde_json::to_value(fixture()).unwrap();
        value["surprise"] = serde_json::json!(1);
        assert!(serde_json::from_value::<Resume>(value).is_err());
        let mut value = serde_json::to_value(fixture()).unwrap();
        value["sections"][1]["body"]["content"][0]["surprise"] = serde_json::json!(1);
        assert!(serde_json::from_value::<Resume>(value).is_err());
    }

    #[test]
    fn malformed_ids_tags_and_field_refs_are_rejected_when_reading() {
        let valid = serde_json::to_value(fixture()).unwrap();
        let mut bad_id = valid.clone();
        bad_id["id"] = serde_json::json!("not an id");
        let mut bad_lang = valid.clone();
        bad_lang["languages"]["primary"] = serde_json::json!("English");
        let mut bad_key = valid;
        let overrides = bad_key["versions"][1]["overrides"].as_object_mut().unwrap();
        overrides.insert("nonsense".into(), serde_json::json!({}));
        for value in [bad_id, bad_lang, bad_key] {
            assert!(serde_json::from_value::<Resume>(value).is_err());
        }
    }

    #[test]
    fn photo_and_source_are_references_to_files_and_absent_when_unset() {
        let mut resume = fixture();
        let json = resume.to_json_pretty().unwrap();
        assert!(!json.contains("\"photo\"") && !json.contains("\"source\""));
        resume.header.photo = Some(Photo {
            file: "photo.jpg".into(),
            media_type: PhotoType::Jpeg,
        });
        resume.source = Some(SourceFile {
            file: "original.docx".into(),
            kind: SourceKind::Docx,
        });
        let value = serde_json::to_value(&resume).unwrap();
        assert_eq!(
            value["header"]["photo"],
            serde_json::json!({"file": "photo.jpg", "media_type": "jpeg"})
        );
        assert_eq!(
            value["source"],
            serde_json::json!({"file": "original.docx", "kind": "docx"})
        );
        assert_eq!(serde_json::from_value::<Resume>(value).unwrap(), resume);
    }

    #[test]
    fn a_photo_file_is_named_photo_dash_eight_hex_digits_dot_jpg() {
        assert_eq!(photo_file_name("0123abcd"), "photo-0123abcd.jpg");
        assert!(is_photo_file_name("photo-0123abcd.jpg"));
        for other in [
            "photo.jpg",
            "photo-0123ABCD.jpg",
            "photo-0123abc.jpg",
            "photo-0123abcde.jpg",
            "photo-0123abcd.png",
            "original.pdf",
        ] {
            assert!(!is_photo_file_name(other), "{other}");
        }
    }

    #[test]
    fn the_picture_of_a_json_copy_goes_in_and_out_of_the_photo_reference() {
        let mut resume = fixture();
        let mut bare = serde_json::to_value(&resume).unwrap();
        assert!(!embed_photo_data(&mut bare, "AAAA".to_owned()));
        assert_eq!(take_photo_data(&mut bare), None);
        resume.header.photo = Some(Photo {
            file: "photo-0123abcd.jpg".into(),
            media_type: PhotoType::Jpeg,
        });
        let mut value = serde_json::to_value(&resume).unwrap();
        assert!(embed_photo_data(&mut value, "AAAA".to_owned()));
        assert_eq!(value["header"]["photo"]["data"], "AAAA");
        assert_eq!(take_photo_data(&mut value), Some(serde_json::json!("AAAA")));
        assert_eq!(serde_json::from_value::<Resume>(value).unwrap(), resume);
    }

    #[test]
    fn a_json_copy_carries_the_picture_in_the_photo_after_its_media_type() {
        let mut resume = fixture();
        assert_eq!(
            resume.to_json_copy_pretty(Some("AAAA")).unwrap(),
            resume.to_json_pretty().unwrap()
        );
        resume.header.photo = Some(Photo {
            file: "photo-0123abcd.jpg".into(),
            media_type: PhotoType::Jpeg,
        });
        assert_eq!(
            resume.to_json_copy_pretty(None).unwrap(),
            resume.to_json_pretty().unwrap()
        );
        let copy = resume.to_json_copy_pretty(Some("AAAA")).unwrap();
        assert!(
            copy.contains("\"media_type\": \"jpeg\",\n      \"data\": \"AAAA\"\n    }"),
            "{copy}"
        );
        let mut value: serde_json::Value = serde_json::from_str(&copy).unwrap();
        assert_eq!(take_photo_data(&mut value), Some(serde_json::json!("AAAA")));
        assert_eq!(serde_json::from_value::<Resume>(value).unwrap(), resume);
    }

    #[test]
    fn nodes_lists_every_id_once_with_its_kind() {
        let resume = fixture();
        let nodes = resume.nodes();
        let unique: std::collections::BTreeSet<_> = nodes.iter().map(|(id, _)| id).collect();
        assert_eq!(unique.len(), nodes.len());
        assert_eq!(
            nodes.iter().filter(|(_, k)| *k == NodeKind::Bullet).count(),
            7
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|(_, k)| *k == NodeKind::Version)
                .count(),
            3
        );
    }
}
