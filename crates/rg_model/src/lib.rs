//! The document model of the resume generator: schema, ids, localized text, versions, ops with
//! undo, resolving a version in a language, and validation.
//!
//! Every change to a [`Resume`] is an [`Op`]; [`apply`] validates it, applies it and returns the
//! inverse, and [`History`] groups ops into undo steps. [`resolve()`] produces the
//! [`ResolvedResume`] that layout consumes.

pub mod date;
pub mod error;
pub mod field;
#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures;
pub mod history;
pub mod id;
pub mod input;
pub mod lang;
pub mod node;
pub mod op;
pub mod ops;
pub mod phone_regions;
pub mod resolve;
pub mod resume;
pub mod section;
pub mod styled_text;
pub mod text;
pub mod validate;
pub mod version;

#[cfg(test)]
mod properties;
#[cfg(test)]
mod testing;

pub use date::{DateEnd, DateError, DateRange, PartialDate};
pub use error::{OpError, ParseError};
pub use field::{FieldKind, FieldRef};
pub use history::{CoalesceKey, History};
pub use id::{CONTACTS_ID, HEADER_ID, IdSource, NodeId, RandomIds, SeededIds};
pub use input::{
    DateInput, PhoneInput, format_phone_international, is_email_address, is_web_address,
    parse_date, parse_phone_input, phone_calling_code,
};
pub use lang::{LangTag, Languages};
pub use node::{NodeData, NodeKind, ParentRef};
pub use op::{NodeValue, Op, TextScope, apply, apply_all};
pub use phone_regions::{
    PhoneRegion, calling_code, example_national_phone, leading_calling_code,
    main_region_of_calling_code, phone_regions,
};
pub use resolve::{ResolvedResume, resolve, untranslated_fields};
pub use resume::{
    Contact, Header, LinkKind, PHOTO_DATA_FIELD, Photo, PhotoType, Resume, SCHEMA_VERSION,
    embed_photo_data, is_photo_file_name, is_plain_file_name, photo_file_name, take_photo_data,
};
pub use section::{
    BodyKind, Bullet, Entry, Item, ItemsDisplay, Keyword, LanguageItem, Section, SectionBody,
    SectionKind, SectionSettings, Skill, SkillGroup,
};
pub use styled_text::{StyledText, TextStyle};
pub use text::{Text, count_words};
pub use validate::{Issue, validate};
pub use version::{
    Accent, AccentName, DateStyle, Density, FontChoice, JobChange, JobTarget, PageSize, ThemeRef,
    Version, VersionDesign, VersionPatch,
};
