//! Views and values of the on-page controls: block geometry, dates, contacts, tags, section
//! settings and the vocabulary behind the suggestions.

use rg_check::search_vocabulary;
use rg_model::{
    BodyKind, Contact, DateEnd, DateRange, ItemsDisplay, LinkKind, PartialDate, is_email_address,
    is_web_address, parse_phone_input,
};
use rg_session::{
    BlockKind, ContactValue, DateField, EntryDates, NewContact, PageBlocks, SectionInfo, TagKind,
    TagLine,
};

use super::editing::RectView;
use super::views::{SectionKindView, count};

/// What a block of the page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKindView {
    /// The contact line.
    Contacts,
    /// A section.
    Section,
    /// An entry.
    Entry,
    /// A bullet.
    Bullet,
}

/// What a section holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKindView {
    /// A text.
    Prose,
    /// Entries (jobs, schools, projects).
    Entries,
    /// Groups of skills.
    SkillGroups,
    /// Spoken languages.
    Languages,
    /// Short items.
    Items,
}

/// A block on one page, across the whole text column.
#[derive(Debug, Clone, PartialEq)]
pub struct PageBlockView {
    /// The node: `contacts`, a section, an entry or a bullet.
    pub node: String,
    /// What it is.
    pub kind: BlockKindView,
    /// The section it belongs to.
    pub section: String,
    /// For a section, what it holds.
    pub body: Option<BodyKindView>,
    /// Zero-based page index.
    pub page: u32,
    /// The block in points from the page's top-left corner.
    pub rect: RectView,
}

/// The left and right edge of the text column of a page, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnView {
    /// Left edge.
    pub left: f32,
    /// Right edge.
    pub right: f32,
}

/// The blocks of the pages, outer blocks before the blocks inside them.
#[derive(Debug, Clone, PartialEq)]
pub struct PageBlocksView {
    /// The blocks.
    pub blocks: Vec<PageBlockView>,
    /// The column of each page.
    pub columns: Vec<ColumnView>,
}

impl From<PageBlocks> for PageBlocksView {
    fn from(blocks: PageBlocks) -> Self {
        Self {
            blocks: blocks
                .blocks
                .into_iter()
                .map(|block| PageBlockView {
                    node: block.node.to_string(),
                    kind: match block.kind {
                        BlockKind::Contacts => BlockKindView::Contacts,
                        BlockKind::Section => BlockKindView::Section,
                        BlockKind::Entry => BlockKindView::Entry,
                        BlockKind::Bullet => BlockKindView::Bullet,
                    },
                    section: block.section.to_string(),
                    body: block.body.map(Into::into),
                    page: count(block.page),
                    rect: block.rect.into(),
                })
                .collect(),
            columns: blocks
                .columns
                .into_iter()
                .map(|(left, right)| ColumnView { left, right })
                .collect(),
        }
    }
}

impl From<BodyKind> for BodyKindView {
    fn from(kind: BodyKind) -> Self {
        match kind {
            BodyKind::Prose => Self::Prose,
            BodyKind::Entries => Self::Entries,
            BodyKind::SkillGroups => Self::SkillGroups,
            BodyKind::Languages => Self::Languages,
            BodyKind::Items => Self::Items,
        }
    }
}

/// Start or end of an entry's dates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateFieldView {
    /// The start.
    Start,
    /// The end.
    End,
}

impl From<DateFieldView> for DateField {
    fn from(field: DateFieldView) -> Self {
        match field {
            DateFieldView::Start => Self::Start,
            DateFieldView::End => Self::End,
        }
    }
}

/// A year and, when known, a month (1 to 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartialDateView {
    /// The year.
    pub year: u16,
    /// The month, if the date has one.
    pub month: Option<u8>,
}

impl From<PartialDate> for PartialDateView {
    fn from(date: PartialDate) -> Self {
        Self {
            year: date.year,
            month: date.month,
        }
    }
}

/// How an entry's dates end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateEndView {
    /// No end is shown.
    None,
    /// Still going ("Present").
    Present,
    /// Ended at `end`.
    Date,
}

/// Something typed into a date that is not a date yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateDraftView {
    /// What was typed.
    pub text: String,
    /// Why it is not stored.
    pub reason: String,
}

/// The dates of an entry and the drafts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryDatesView {
    /// The start.
    pub start: Option<PartialDateView>,
    /// How the end is given.
    pub end_kind: DateEndView,
    /// The end date when `end_kind` is `Date`.
    pub end: Option<PartialDateView>,
    /// The start as typed, while it is not a date.
    pub start_draft: Option<DateDraftView>,
    /// The end as typed, while it is not a date.
    pub end_draft: Option<DateDraftView>,
}

impl From<EntryDates> for EntryDatesView {
    fn from(state: EntryDates) -> Self {
        let DateRange { start, end } = state.dates;
        let draft = |field: DateField| {
            state
                .drafts
                .iter()
                .find(|draft| draft.field == field)
                .map(|draft| DateDraftView {
                    text: draft.text.clone(),
                    reason: draft.reason.clone(),
                })
        };
        Self {
            start: start.map(Into::into),
            end_kind: match end {
                DateEnd::None => DateEndView::None,
                DateEnd::Present => DateEndView::Present,
                DateEnd::Date(_) => DateEndView::Date,
            },
            end: match end {
                DateEnd::Date(date) => Some(date.into()),
                _ => None,
            },
            start_draft: draft(DateField::Start),
            end_draft: draft(DateField::End),
        }
    }
}

/// What a contact is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKindView {
    /// A place.
    Location,
    /// An email address.
    Email,
    /// A phone number.
    Phone,
    /// A link.
    Link,
}

/// What a link is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKindView {
    /// The `LinkedIn` profile.
    LinkedIn,
    /// The `GitHub` profile.
    GitHub,
    /// A website.
    Website,
    /// Anything else.
    Other,
}

impl From<LinkKind> for LinkKindView {
    fn from(kind: LinkKind) -> Self {
        match kind {
            LinkKind::LinkedIn => Self::LinkedIn,
            LinkKind::GitHub => Self::GitHub,
            LinkKind::Website => Self::Website,
            LinkKind::Other => Self::Other,
        }
    }
}

impl From<LinkKindView> for LinkKind {
    fn from(kind: LinkKindView) -> Self {
        match kind {
            LinkKindView::LinkedIn => Self::LinkedIn,
            LinkKindView::GitHub => Self::GitHub,
            LinkKindView::Website => Self::Website,
            LinkKindView::Other => Self::Other,
        }
    }
}

/// A contact with its value as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactView {
    /// The contact's node id.
    pub id: String,
    /// What it is.
    pub kind: ContactKindView,
    /// The address, the E.164 number, the URL or the place.
    pub value: String,
    /// For a phone, the region its number is formatted for.
    pub region: Option<String>,
    /// For a link, what it is.
    pub link_kind: Option<LinkKindView>,
}

impl ContactView {
    pub(crate) fn of(contact: &Contact, lang: &rg_model::LangTag) -> Self {
        let (kind, value, region, link_kind) = match contact {
            Contact::Location { text, .. } => (
                ContactKindView::Location,
                text.get(lang).unwrap_or_default().to_owned(),
                None,
                None,
            ),
            Contact::Email { address, .. } => (ContactKindView::Email, address.clone(), None, None),
            Contact::Phone { number, region, .. } => {
                (ContactKindView::Phone, number.clone(), region.clone(), None)
            }
            Contact::Link { kind, url, .. } => (
                ContactKindView::Link,
                url.clone(),
                None,
                Some((*kind).into()),
            ),
        };
        Self {
            id: contact.id().to_string(),
            kind,
            value,
            region,
            link_kind,
        }
    }
}

/// A new contact or a value for one. `value` is an address, a number as the person typed it
/// (read in `region` when it has no country code) or a URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactInput {
    /// The kind.
    pub kind: ContactKindView,
    /// What was typed.
    pub value: String,
    /// The region a phone number is read in.
    pub region: Option<String>,
    /// For a link, what it is; when not given, what its address says (a `LinkedIn` or `GitHub`
    /// profile, else a website).
    pub link_kind: Option<LinkKindView>,
}

impl ContactInput {
    /// The new contact, or `None` while the value is not one of its kind: a phone number that
    /// is not a valid number, an email address or a web address that is not one yet.
    pub(crate) fn new_contact(self) -> Option<NewContact> {
        if !is_contact_value(self.clone()) {
            return None;
        }
        Some(match self.kind {
            ContactKindView::Location => NewContact::Location(self.value),
            ContactKindView::Email => NewContact::Email(self.value.trim().to_owned()),
            ContactKindView::Phone => {
                let phone = parse_phone_input(&self.value, self.region.as_deref());
                NewContact::Phone {
                    number: phone.number?,
                    region: phone.region,
                }
            }
            ContactKindView::Link => NewContact::Link {
                kind: self
                    .link_kind
                    .map_or_else(|| LinkKind::of_url(&self.value), Into::into),
                url: self.value,
            },
        })
    }

    /// The value for an existing contact of the same kind.
    pub(crate) fn value(self) -> Option<ContactValue> {
        Some(match self.new_contact()? {
            NewContact::Email(address) => ContactValue::Email(address),
            NewContact::Phone { number, region } => ContactValue::Phone { number, region },
            NewContact::Link { kind, url } => ContactValue::Link { kind, url },
            NewContact::Location(_) => return None,
        })
    }
}

/// Whether `input` holds a value of its kind: an email address, a valid phone number, a web
/// address or, for a place, any text.
#[flutter_rust_bridge::frb(sync)]
pub fn is_contact_value(input: ContactInput) -> bool {
    let value = input.value.trim();
    match input.kind {
        ContactKindView::Location => !value.is_empty(),
        ContactKindView::Email => is_email_address(value),
        ContactKindView::Phone => parse_phone_input(value, input.region.as_deref())
            .number
            .is_some(),
        ContactKindView::Link => is_web_address(value),
    }
}

/// A phone number as typed: what the field shows and what is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneInputView {
    /// What the field shows.
    pub display: String,
    /// The E.164 number, or none while the text is not a number.
    pub number: Option<String>,
    /// The region of the number.
    pub region: Option<String>,
}

/// Reads a phone number typed into the contact field (see `rg_model::parse_phone_input`).
#[flutter_rust_bridge::frb(sync)]
pub fn read_phone(text: String, region: Option<String>) -> PhoneInputView {
    let input = parse_phone_input(&text, region.as_deref());
    PhoneInputView {
        display: input.display,
        number: input.number,
        region: input.region,
    }
}

/// What a line of tags is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagKindView {
    /// Skills of a group.
    Skills,
    /// Keywords of an entry.
    Keywords,
    /// Items of a list section.
    Items,
}

/// One tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagView {
    /// The node.
    pub id: String,
    /// The text.
    pub text: String,
}

/// A line of tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagLineView {
    /// The group, entry or section that holds the tags.
    pub owner: String,
    /// What the tags are.
    pub kind: TagKindView,
    /// The label before the tags.
    pub label: Option<String>,
    /// The tags.
    pub tags: Vec<TagView>,
}

impl From<TagLine> for TagLineView {
    fn from(line: TagLine) -> Self {
        Self {
            owner: line.owner.to_string(),
            kind: match line.kind {
                TagKind::Skills => TagKindView::Skills,
                TagKind::Keywords => TagKindView::Keywords,
                TagKind::Items => TagKindView::Items,
            },
            label: line.label,
            tags: line
                .tags
                .into_iter()
                .map(|tag| TagView {
                    id: tag.id.to_string(),
                    text: tag.text,
                })
                .collect(),
        }
    }
}

/// A term of the vocabulary that suggests itself while typing a tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestionView {
    /// The canonical spelling.
    pub name: String,
}

/// Terms that start with `prefix` or have a word that does, at most `limit`.
#[flutter_rust_bridge::frb(sync)]
pub fn suggest_terms(prefix: String, limit: u32) -> Vec<SuggestionView> {
    search_vocabulary(&prefix, limit as usize)
        .into_iter()
        .map(|suggestion| SuggestionView {
            name: suggestion.name.to_owned(),
        })
        .collect()
}

/// The settings of a section that the page offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionInfoView {
    /// The kind of section.
    pub kind: SectionKindView,
    /// What it holds.
    pub body: BodyKindView,
    /// Items are shown in a row, not as bullets.
    pub items_in_row: bool,
    /// The label before the keywords of each entry.
    pub keywords_label: String,
}

impl From<SectionInfo> for SectionInfoView {
    fn from(info: SectionInfo) -> Self {
        Self {
            kind: info.kind.into(),
            body: info.body.into(),
            items_in_row: info.items == ItemsDisplay::InRow,
            keywords_label: info.keywords_label,
        }
    }
}

#[cfg(test)]
mod tests {
    use rg_model::{DateRange, NodeId};
    use rg_scene::Rect;
    use rg_session::{Draft, PageBlock};

    use super::*;

    fn input(kind: ContactKindView, value: &str) -> ContactInput {
        ContactInput {
            kind,
            value: value.to_owned(),
            region: Some("DE".to_owned()),
            link_kind: None,
        }
    }

    #[test]
    fn a_link_is_a_linkedin_or_github_profile_by_its_address() {
        let kind = |url: &str| match input(ContactKindView::Link, url).new_contact() {
            Some(NewContact::Link { kind, .. }) => kind,
            other => panic!("{other:?}"),
        };
        assert_eq!(kind("linkedin.com/in/alexmorgan"), LinkKind::LinkedIn);
        assert_eq!(kind("https://www.github.com/amorgan"), LinkKind::GitHub);
        assert_eq!(kind("alexmorgan.dev"), LinkKind::Website);
    }

    #[test]
    fn a_phone_is_read_in_its_region_before_it_is_stored() {
        let new = input(ContactKindView::Phone, "0151 23456789")
            .new_contact()
            .expect("a valid number");
        assert_eq!(
            new,
            NewContact::Phone {
                number: "+4915123456789".to_owned(),
                region: Some("DE".to_owned()),
            }
        );
        assert_eq!(
            input(ContactKindView::Phone, "0151 2").new_contact(),
            None,
            "a half-typed number is not stored"
        );
    }

    #[test]
    fn an_email_and_a_link_pass_as_typed_and_a_link_is_a_website_by_default() {
        assert_eq!(
            input(ContactKindView::Email, "a@b.example").value(),
            Some(ContactValue::Email("a@b.example".to_owned()))
        );
        assert_eq!(
            input(ContactKindView::Link, "https://x.example").value(),
            Some(ContactValue::Link {
                kind: LinkKind::Website,
                url: "https://x.example".to_owned(),
            })
        );
        assert_eq!(input(ContactKindView::Location, "Berlin").value(), None);
    }

    #[test]
    fn the_phone_the_field_shows_is_international() {
        let phone = read_phone("0151 23456789".to_owned(), Some("DE".to_owned()));
        assert_eq!(phone.display, "+49 1512 3456789");
        assert_eq!(phone.number.as_deref(), Some("+4915123456789"));
        assert_eq!(read_phone("12".to_owned(), None).number, None);
    }

    #[test]
    fn suggestions_come_from_the_vocabulary() {
        let names: Vec<String> = suggest_terms("pyt".to_owned(), 5)
            .into_iter()
            .map(|suggestion| suggestion.name)
            .collect();
        assert!(names.contains(&"Python".to_owned()), "{names:?}");
        assert_eq!(suggest_terms("zzzz".to_owned(), 5).len(), 0);
    }

    #[test]
    fn the_dates_view_carries_stored_dates_and_the_draft_of_each_end() {
        let node = NodeId::header();
        let view = EntryDatesView::from(EntryDates {
            dates: DateRange {
                start: Some(PartialDate {
                    year: 2021,
                    month: Some(3),
                }),
                end: DateEnd::Present,
            },
            drafts: vec![Draft {
                node,
                field: DateField::End,
                text: "mar 2x".to_owned(),
                reason: "not a date".to_owned(),
            }],
        });
        assert_eq!(
            view.start,
            Some(PartialDateView {
                year: 2021,
                month: Some(3)
            })
        );
        assert_eq!(view.end_kind, DateEndView::Present);
        assert_eq!(view.start_draft, None);
        assert_eq!(view.end_draft.expect("draft").text, "mar 2x");
    }

    #[test]
    fn blocks_keep_their_kind_page_and_rectangle() {
        let node = NodeId::contacts();
        let view = PageBlocksView::from(PageBlocks {
            blocks: vec![PageBlock {
                node: node.clone(),
                kind: BlockKind::Contacts,
                section: node,
                body: None,
                page: 1,
                rect: Rect::new(10.0, 20.0, 30.0, 40.0),
            }],
            columns: vec![(10.0, 40.0), (12.0, 42.0)],
        });
        assert_eq!(view.blocks[0].kind, BlockKindView::Contacts);
        assert_eq!(view.blocks[0].page, 1);
        assert_eq!(view.blocks[0].rect.height, 40.0);
        assert_eq!(view.columns[1].left, 12.0);
    }
}
