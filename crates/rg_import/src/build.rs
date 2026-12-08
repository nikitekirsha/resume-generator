//! From a [`Parsed`] resume to a draft: ids, texts in the resume's language, and the doubts.

use jiff::Timestamp;
use rg_i18n::{tr, trf, trn};
use rg_model::{
    Bullet, Contact, DateEnd, DateRange, Entry, FieldKind, FieldRef, Header, IdSource, Item,
    ItemsDisplay, Keyword, LangTag, LanguageItem, NodeId, Resume, SCHEMA_VERSION, Section,
    SectionBody, SectionKind, SectionSettings, Text, Version,
};

use crate::draft::{
    Doubt, DoubtId, DoubtKind, DoubtTarget, ImportDraft, ImportStats, OriginalFile, Resolution,
    SkillGrouping,
};
use crate::language::Lang;
use crate::parse::contacts::ParsedContact;
use crate::parse::dates::DatePart;
use crate::parse::model::{Parsed, ParsedBody, ParsedEntry, ParsedGroup, ParsedSection};
use crate::parse::vocab::{SKILL_CATEGORIES, other_skills_label, skill_category};
use crate::review::long_range;

/// A list of skills this long without groups is worth grouping.
const GROUPING_THRESHOLD: usize = 8;

fn text(lang: &LangTag, value: &str) -> Text {
    let value = value.trim();
    if value.is_empty() {
        Text::new()
    } else {
        Text::of(lang, value)
    }
}

struct Builder<'a, I: IdSource> {
    ids: &'a mut I,
    lang: LangTag,
    code: &'static str,
    doubts: Vec<Doubt>,
    next_doubt: u32,
}

impl<I: IdSource> Builder<'_, I> {
    fn doubt(
        &mut self,
        target: DoubtTarget,
        kind: DoubtKind,
        message: String,
        detail: String,
        suggestion: Option<Resolution>,
    ) {
        let id = DoubtId(self.next_doubt);
        self.next_doubt += 1;
        self.doubts.push(Doubt {
            id,
            target,
            kind,
            message,
            detail,
            suggestion,
        });
    }

    fn contact(&mut self, parsed: &ParsedContact) -> Contact {
        let id = self.ids.next_id();
        match parsed {
            ParsedContact::Location(place) => Contact::Location {
                id,
                text: text(&self.lang, place),
            },
            ParsedContact::Email(address) => Contact::Email {
                id,
                address: address.clone(),
            },
            ParsedContact::Phone { number, region } => Contact::Phone {
                id,
                number: number.clone(),
                region: region.clone(),
            },
            ParsedContact::Link { kind, url } => Contact::Link {
                id,
                kind: *kind,
                url: url.clone(),
            },
        }
    }

    fn entry(&mut self, parsed: &ParsedEntry, kind: SectionKind) -> Entry {
        let id = self.ids.next_id();
        let mut dates = parsed.dates;
        let mut order_fixed = false;
        if dates.validate().is_err()
            && let (Some(start), DateEnd::Date(end)) = (dates.start, dates.end)
        {
            dates = DateRange {
                start: Some(end),
                end: DateEnd::Date(start),
            };
            order_fixed = true;
        }
        let label = [&parsed.organization, &parsed.title]
            .into_iter()
            .find(|s| !s.is_empty())
            .map_or_else(|| tr("Entry").into_owned(), String::clone);
        let entry_target = DoubtTarget::Node(id.clone());
        let set_dates = Some(Resolution::SetDates {
            entry: id.clone(),
            dates,
        });
        if order_fixed {
            self.doubt(
                entry_target.clone(),
                DoubtKind::DatesOutOfOrder,
                trf(
                    "{entry}: the end date is before the start date",
                    &[("entry", &label)],
                ),
                trf(
                    "Swapped to {dates}. Confirm or edit.",
                    &[("dates", &long_range(dates))],
                ),
                set_dates.clone(),
            );
        } else if !parsed.ambiguities.is_empty() {
            let reads: Vec<String> = parsed
                .ambiguities
                .iter()
                .map(|a| match a.part {
                    DatePart::Start => trf("start date reads \"{text}\"", &[("text", &a.text)]),
                    DatePart::End => trf("end date reads \"{text}\"", &[("text", &a.text)]),
                })
                .collect();
            self.doubt(
                entry_target.clone(),
                DoubtKind::AmbiguousDate,
                trf(
                    "{entry}: {reads}",
                    &[("entry", &label), ("reads", &reads.join(&tr(" and ")))],
                ),
                trf(
                    "Looks like {dates}. Confirm or edit.",
                    &[("dates", &long_range(dates))],
                ),
                set_dates,
            );
        } else if dates == DateRange::default()
            && matches!(kind, SectionKind::Experience | SectionKind::Education)
        {
            self.doubt(
                entry_target,
                DoubtKind::MissingDates,
                trf("{entry}: no dates found", &[("entry", &label)]),
                tr("Add the dates, or leave the entry undated.").into_owned(),
                None,
            );
        }
        Entry {
            id,
            title: text(&self.lang, &parsed.title),
            organization: text(&self.lang, &parsed.organization),
            place: text(&self.lang, &parsed.place),
            description: text(&self.lang, &parsed.description),
            dates,
            bullets: parsed
                .bullets
                .iter()
                .map(|b| Bullet {
                    id: self.ids.next_id(),
                    text: text(&self.lang, b),
                })
                .collect(),
            keywords: parsed
                .keywords
                .iter()
                .map(|k| Keyword {
                    id: self.ids.next_id(),
                    text: text(&self.lang, k),
                })
                .collect(),
            link: parsed.link.clone(),
        }
    }

    fn skill_groups(
        &mut self,
        groups: &[ParsedGroup],
        section: &NodeId,
    ) -> Vec<rg_model::SkillGroup> {
        let _ = section;
        groups
            .iter()
            .map(|group| {
                let built = crate::resolve::skill_group(
                    &self.lang,
                    &SkillGrouping {
                        label: group.label.clone(),
                        skills: group.skills.clone(),
                    },
                    self.ids,
                );
                if group.label.is_empty() && group.skills.len() >= GROUPING_THRESHOLD {
                    let proposal = propose_grouping(&group.skills, self.code);
                    let count = group.skills.len();
                    let detail = match &proposal {
                        Some(groups) => trf(
                            "Proposed: {groups}.",
                            &[(
                                "groups",
                                &groups
                                    .iter()
                                    .map(|g| g.label.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", "),
                            )],
                        ),
                        None => tr("No grouping could be proposed.").into_owned(),
                    };
                    self.doubt(
                        DoubtTarget::Node(built.id.clone()),
                        DoubtKind::GroupedSkills,
                        trn(
                            count as u64,
                            "{count} skill in one line. Group it?",
                            "{count} skills in one line. Group them?",
                            &[],
                        ),
                        detail,
                        proposal.map(|groups| Resolution::GroupSkills {
                            group: built.id.clone(),
                            groups,
                        }),
                    );
                }
                built
            })
            .collect()
    }

    fn section(&mut self, parsed: &ParsedSection) -> Section {
        let id = self.ids.next_id();
        let mut settings = SectionSettings::default();
        if let Some(label) = &parsed.keywords_label {
            settings.keywords_label = Some(Text::of(&self.lang, label));
        }
        let body = match &parsed.body {
            ParsedBody::Prose(prose) => SectionBody::Prose(text(&self.lang, prose)),
            ParsedBody::Entries(entries) => {
                SectionBody::Entries(entries.iter().map(|e| self.entry(e, parsed.kind)).collect())
            }
            ParsedBody::SkillGroups(groups) => {
                SectionBody::SkillGroups(self.skill_groups(groups, &id))
            }
            ParsedBody::Languages(items) => SectionBody::Languages(
                items
                    .iter()
                    .map(|i| LanguageItem {
                        id: self.ids.next_id(),
                        language: text(&self.lang, &i.language),
                        level: text(&self.lang, &i.level),
                    })
                    .collect(),
            ),
            ParsedBody::Items(items) => {
                settings.items = if parsed.items_in_row {
                    ItemsDisplay::InRow
                } else {
                    ItemsDisplay::AsBullets
                };
                SectionBody::Items(
                    items
                        .iter()
                        .map(|i| Item {
                            id: self.ids.next_id(),
                            text: text(&self.lang, i),
                        })
                        .collect(),
                )
            }
        };
        Section {
            id,
            kind: parsed.kind,
            title: parsed.title.as_ref().map(|t| Text::of(&self.lang, t)),
            settings,
            body,
        }
    }
}

/// Groups skills by the categories of the vocabulary; skills it does not know go to a last group.
/// `None` when fewer than two groups result.
fn propose_grouping(skills: &[String], code: &str) -> Option<Vec<SkillGrouping>> {
    let mut groups: Vec<SkillGrouping> = SKILL_CATEGORIES
        .iter()
        .map(|c| SkillGrouping {
            label: c.label(code).to_owned(),
            skills: Vec::new(),
        })
        .collect();
    let mut other = SkillGrouping {
        label: other_skills_label(code).to_owned(),
        skills: Vec::new(),
    };
    for skill in skills {
        match skill_category(skill) {
            Some(category) => {
                if let Some(group) = groups.iter_mut().find(|g| g.label == category.label(code)) {
                    group.skills.push(skill.clone());
                }
            }
            None => other.skills.push(skill.clone()),
        }
    }
    groups.push(other);
    groups.retain(|g| !g.skills.is_empty());
    (groups.len() >= 2).then_some(groups)
}

fn count_stats(parsed: &Parsed, words: usize, pages: Option<usize>) -> ImportStats {
    let mut stats = ImportStats {
        pages,
        words,
        sections: parsed.sections.len(),
        contacts: parsed.contacts.len(),
        ..ImportStats::default()
    };
    for section in &parsed.sections {
        match &section.body {
            ParsedBody::Entries(entries) => {
                stats.entries += entries.len();
                stats.bullets += entries.iter().map(|e| e.bullets.len()).sum::<usize>();
            }
            ParsedBody::SkillGroups(groups) => {
                stats.skills += groups.iter().map(|g| g.skills.len()).sum::<usize>();
            }
            _ => {}
        }
    }
    stats
}

/// Everything `build` needs besides the parsed resume.
pub(crate) struct BuildInput {
    pub language: Lang,
    pub now: Timestamp,
    pub words: usize,
    pub pages: Option<usize>,
    pub original: Option<OriginalFile>,
}

/// Builds the draft: a valid resume with one version "Main" that includes everything, and the
/// doubts to settle.
pub(crate) fn build(parsed: &Parsed, input: BuildInput, ids: &mut impl IdSource) -> ImportDraft {
    let lang = input.language.tag();
    let mut builder = Builder {
        ids,
        lang: lang.clone(),
        code: input.language.code(),
        doubts: Vec::new(),
        next_doubt: 0,
    };
    let resume_id = builder.ids.next_id();
    let title = [&parsed.headline, &parsed.name]
        .into_iter()
        .find(|s| !s.is_empty())
        .map_or_else(|| tr("Imported resume").into_owned(), |s| (*s).clone());
    let title = title.as_str();
    let mut resume = Resume::new(resume_id, title, lang.clone(), input.now);
    resume.header = Header {
        name: text(&lang, &parsed.name),
        headline: text(&lang, &parsed.headline),
        photo: None,
    };
    resume.contacts = parsed.contacts.iter().map(|c| builder.contact(c)).collect();
    resume.sections = parsed.sections.iter().map(|s| builder.section(s)).collect();
    let main = builder.ids.next_id();
    resume.versions.push(Version::new(main, &tr("Main")));
    debug_assert_eq!(resume.schema_version, SCHEMA_VERSION);

    if parsed.name.is_empty() {
        builder.doubt(
            DoubtTarget::Field(FieldRef::new(NodeId::header(), FieldKind::Name)),
            DoubtKind::MissingName,
            tr("No name found").into_owned(),
            tr("Type the name to put at the top of the resume.").into_owned(),
            None,
        );
    }
    for note in &parsed.notes {
        builder.doubt(
            DoubtTarget::Resume,
            DoubtKind::UnmatchedLine,
            trf("Unmatched line: \"{line}\"", &[("line", &note.text)]),
            tr("It will be kept as a note.").into_owned(),
            None,
        );
    }
    let notes = parsed.notes.iter().map(|n| n.text.clone()).collect();
    let stats = count_stats(parsed, input.words, input.pages);
    ImportDraft::new(resume, notes, builder.doubts, stats, input.original)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_skills_are_grouped_by_category_and_unknown_ones_go_last() {
        let skills: Vec<String> = [
            "Python",
            "SQL",
            "Spark",
            "dbt",
            "AWS",
            "Docker",
            "Basket weaving",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        let groups = propose_grouping(&skills, "en").unwrap();
        let labels: Vec<_> = groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(labels, ["Languages", "Data", "Cloud", "Other"]);
        assert_eq!(groups[2].skills, ["AWS", "Docker"]);
    }

    #[test]
    fn skills_the_vocabulary_does_not_know_give_no_grouping() {
        let skills = vec!["Alpha".to_owned(), "Beta".to_owned()];
        assert_eq!(propose_grouping(&skills, "en"), None);
    }

    #[test]
    fn the_range_of_a_doubt_reads_in_full() {
        use crate::review::short_range;
        let range = DateRange {
            start: Some(rg_model::PartialDate {
                year: 2018,
                month: Some(6),
            }),
            end: DateEnd::Date(rg_model::PartialDate {
                year: 2021,
                month: Some(2),
            }),
        };
        assert_eq!(long_range(range), "June 2018 \u{2013} February 2021");
        assert_eq!(short_range(range), "Jun 2018\u{2013}Feb 2021");
    }
}
