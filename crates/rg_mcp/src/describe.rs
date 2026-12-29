//! A resume as an agent reads it: every node with its id and the name of each text field, so a
//! change can address it. A text is `{ "field", "text" }`, and its node is the id of the object
//! that holds it; `"own_text": true` marks a version's own text (`"same_as_shared": true` when
//! it reads as the shared text does) and `"translated": false` a text shown in the main
//! language for want of a translation. Bold words and links are written as marks,
//! `**bold**` and `[words](address)`. Other flags are left out.

use rg_model::{
    Contact, Entry, FieldKind, FieldRef, LangTag, NodeId, Resume, Section, SectionBody, StyledText,
    Text, Version,
};
use rg_session::{design_state, text_with_marks};
use serde_json::{Value, json};

/// The name agents address a field by: the model's name, except the text of a contact, which
/// is `text` as the editor calls it.
pub fn field_name(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Location => "text",
        other => other.as_str(),
    }
}

struct Reader<'a> {
    resume: &'a Resume,
    version: &'a Version,
    lang: &'a LangTag,
}

/// The resume for `version` in `lang`: the header, contacts, sections with their entries,
/// bullets and skills, the versions with their design and what each hides. Texts are what the version shows in
/// `lang` (its own text, else the shared one, else the main language's). Nodes the version hides
/// are listed with `"included": false` so they can be shown again.
pub fn describe(resume: &Resume, version: &Version, lang: &LangTag) -> Value {
    let reader = Reader {
        resume,
        version,
        lang,
    };
    let contacts_shown = !version.excluded.contains(&NodeId::contacts());
    let mut value = json!({
        "id": resume.id,
        "name": resume.name,
        "version": { "id": version.id, "name": version.name },
        "language": lang,
        "languages": resume.languages.all().collect::<Vec<_>>(),
        "primary_language": resume.languages.primary,
        "header": {
            "id": NodeId::header(),
            "name": reader.text(&NodeId::header(), FieldKind::Name, &resume.header.name),
            "headline": reader.text(&NodeId::header(), FieldKind::Headline, &resume.header.headline),
        },
        "contacts": {
            "id": NodeId::contacts(),
            "included": contacts_shown,
            "items": resume.contacts.iter().map(|c| reader.contact(c, contacts_shown)).collect::<Vec<_>>(),
        },
        "sections": resume.sections.iter().map(|s| reader.section(s)).collect::<Vec<_>>(),
        "job_post": version.job.as_ref().map(|job| job.text.clone()),
        "versions": resume.versions.iter().map(|v| version_summary(resume, v)).collect::<Vec<_>>(),
    });
    mark_hidden_in_languages(&mut value, resume);
    value
}

/// Adds `"hidden_in_languages": ["de"]` to every node of `value` a language leaves out, so
/// the node tree says where each node shows without listing the languages on every node.
fn mark_hidden_in_languages(value: &mut Value, resume: &Resume) {
    match value {
        Value::Array(items) => {
            for item in items {
                mark_hidden_in_languages(item, resume);
            }
        }
        Value::Object(object) => {
            let languages: Vec<&str> =
                object
                    .get("id")
                    .and_then(Value::as_str)
                    .map_or_default(|id| {
                        resume
                            .languages
                            .hidden
                            .iter()
                            .filter(|(_, nodes)| nodes.iter().any(|node| node.as_str() == id))
                            .map(|(lang, _)| lang.as_str())
                            .collect()
                    });
            if !languages.is_empty() && object.contains_key("included") {
                object.insert("hidden_in_languages".to_owned(), json!(languages));
            }
            for (key, child) in object.iter_mut() {
                // The version summaries name nodes too, but only what each version hides.
                if key != "versions" {
                    mark_hidden_in_languages(child, resume);
                }
            }
        }
        _ => {}
    }
}

/// Section `id` alone, as [`describe`] lists it, with the resume and version it belongs to;
/// `None` when the resume has no such section.
pub fn describe_section(
    resume: &Resume,
    version: &Version,
    lang: &LangTag,
    id: &NodeId,
) -> Option<Value> {
    let section = resume.sections.iter().find(|s| &s.id == id)?;
    let reader = Reader {
        resume,
        version,
        lang,
    };
    let mut value = json!({
        "id": resume.id,
        "name": resume.name,
        "version": { "id": version.id, "name": version.name },
        "language": lang,
        "section": reader.section(section),
    });
    mark_hidden_in_languages(&mut value, resume);
    Some(value)
}

fn version_summary(resume: &Resume, version: &Version) -> Value {
    let own_texts: usize = version
        .overrides
        .values()
        .map(|text| text.iter().count())
        .sum();
    json!({
        "id": version.id,
        "name": version.name,
        "design": design_state(&version.design),
        "has_job_post": version.job.is_some(),
        "own_texts": own_texts,
        "sections": resume.sections.iter().map(|section| json!({
            "id": section.id,
            "included": !version.excluded.contains(&section.id),
        })).collect::<Vec<_>>(),
        "hidden_nodes": version.excluded,
    })
}

impl Reader<'_> {
    fn text(&self, node: &NodeId, kind: FieldKind, shared: &Text) -> Value {
        let field = FieldRef::new(node.clone(), kind);
        let own = self.version.overrides.get(&field);
        let primary = &self.resume.languages.primary;
        let pick = |lang: &LangTag| -> Option<(&StyledText, bool)> {
            own.and_then(|t| t.get_filled(lang))
                .map(|t| (t, true))
                .or_else(|| shared.get_filled(lang).map(|t| (t, false)))
        };
        let found = pick(self.lang);
        let translated = found.is_some() || self.lang == primary;
        let found = found.or_else(|| pick(primary));
        let own_text = found.is_some_and(|(_, own)| own);
        let text = found.map_or_default(|(text, _)| text_with_marks(text, kind));
        let mut value = json!({ "field": field_name(kind), "text": text });
        if own_text {
            value["own_text"] = json!(true);
            // An own text that repeats the shared one keeps the version from following it.
            if shared.get_filled(self.lang) == found.map(|(text, _)| text) {
                value["same_as_shared"] = json!(true);
            }
        }
        if !translated {
            value["translated"] = json!(false);
        }
        value
    }

    fn included(&self, node: &NodeId, parent_included: bool) -> bool {
        parent_included && !self.version.excluded.contains(node)
    }

    fn contact(&self, contact: &Contact, shown: bool) -> Value {
        let included = self.included(contact.id(), shown);
        match contact {
            Contact::Location { id, text } => json!({
                "id": id, "kind": "text", "included": included,
                "text": self.text(id, FieldKind::Location, text),
            }),
            Contact::Email { id, address } => json!({
                "id": id, "kind": "email", "included": included, "value": address,
            }),
            Contact::Phone { id, number, .. } => json!({
                "id": id, "kind": "phone", "included": included, "value": number,
            }),
            Contact::Link { id, kind, url } => json!({
                "id": id, "kind": "link", "link_kind": kind, "included": included, "value": url,
            }),
        }
    }

    fn section(&self, section: &Section) -> Value {
        let included = self.included(&section.id, true);
        let title = section.title.clone().unwrap_or_default();
        let body = match &section.body {
            SectionBody::Prose(text) => {
                json!({ "text": self.text(&section.id, FieldKind::Prose, text) })
            }
            SectionBody::Entries(entries) => {
                json!({ "entries": entries.iter().map(|e| self.entry(e, included)).collect::<Vec<_>>() })
            }
            SectionBody::SkillGroups(groups) => json!({
                "skill_groups": groups.iter().map(|group| {
                    let shown = self.included(&group.id, included);
                    json!({
                        "id": group.id,
                        "included": shown,
                        "label": self.text(&group.id, FieldKind::GroupLabel, &group.label),
                        "skills": group.skills.iter().map(|skill| json!({
                            "id": skill.id,
                            "included": self.included(&skill.id, shown),
                            "name": self.text(&skill.id, FieldKind::Skill, &skill.name),
                        })).collect::<Vec<_>>(),
                    })
                }).collect::<Vec<_>>(),
            }),
            SectionBody::Languages(items) => json!({
                "languages": items.iter().map(|item| json!({
                    "id": item.id,
                    "included": self.included(&item.id, included),
                    "language": self.text(&item.id, FieldKind::Language, &item.language),
                    "level": self.text(&item.id, FieldKind::Level, &item.level),
                })).collect::<Vec<_>>(),
            }),
            SectionBody::Items(items) => json!({
                "items": items.iter().map(|item| json!({
                    "id": item.id,
                    "included": self.included(&item.id, included),
                    "text": self.text(&item.id, FieldKind::Item, &item.text),
                })).collect::<Vec<_>>(),
            }),
        };
        json!({
            "id": section.id,
            "kind": section.kind,
            "included": included,
            "title": self.text(&section.id, FieldKind::SectionTitle, &title),
            "content": body,
        })
    }

    fn entry(&self, entry: &Entry, section_included: bool) -> Value {
        let included = self.included(&entry.id, section_included);
        let mut value = json!({
            "id": entry.id,
            "included": included,
            "title": self.text(&entry.id, FieldKind::Title, &entry.title),
            "organization": self.text(&entry.id, FieldKind::Organization, &entry.organization),
            "place": self.text(&entry.id, FieldKind::Place, &entry.place),
            "description": self.text(&entry.id, FieldKind::Description, &entry.description),
            "dates": entry.dates,
            "link": entry.link_in(self.lang),
            "bullets": entry.bullets.iter().map(|bullet| json!({
                "id": bullet.id,
                "included": self.included(&bullet.id, included),
                "text": self.text(&bullet.id, FieldKind::Bullet, &bullet.text),
            })).collect::<Vec<_>>(),
            "keywords": entry.keywords.iter().map(|keyword| json!({
                "id": keyword.id,
                "text": self.text(&keyword.id, FieldKind::Keyword, &keyword.text),
            })).collect::<Vec<_>>(),
        });
        if entry.own_links.contains_key(self.lang) {
            value["own_link"] = json!(true);
            value["shared_link"] = json!(entry.link);
        }
        value
    }
}
