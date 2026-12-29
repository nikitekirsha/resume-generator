# Core model

The document model of `rg_model`. It is the schema of the resume file, the input of layout and the
target of every op (editor, agents).

## Identifiers

Every addressable node has a `NodeId`: 10 characters from the base32 alphabet
`abcdefghijkmnpqrstuvwxyz23456789`, unique within the document and stable for its lifetime. Two ids
are fixed: `header` and `contacts` (the contact block). Ids come from an `IdSource`: random in the
application, seeded in tests.

A text field is addressed by `FieldRef { node, field }`, written as `"<node>.<field>"`, for example
`"k3m9x2pq7a.title"`. Field kinds: name, headline, section_title, prose, title, organization,
place, description, bullet, keyword, group_label, skill, language, level, item, location,
keywords_label.

## Localized text

`Text` maps language tags (`en`, `de`, `pt-BR`) to strings; an empty string counts as missing.
Each string may have styled parts, bold or a link: it is stored as a plain string, or as a list of
its parts when some are styled, for example `["Cut costs by ", { "text": "40%", "bold": true }]`
(`StyledText`). Only prose, description, bullet and item fields take styles (`FieldKind::is_styled`);
styles in any other field are an error.

Names of companies, tools and places are texts like any other: a language without them is
untranslated.

## Document

```
Resume
  schema_version (1), id, name                  name is the library title ("Data engineer")
  languages        primary, others, exported; hidden (optional): per language, the ids it
                   leaves out in every version
  header           name, headline: Text; photo (optional): file name in the resume's asset
                   folder + media type (JPEG, PNG or WebP; a photo the app stores is a square
                   JPEG named photo-<first 8 hex digits of its BLAKE3 hash>.jpg)
  contacts[]       location (Text) | email | phone (E.164 number, region) | link (kind, url)
  sections[]       order is shared by all versions
    id, kind, title: Text?                       no title: the localized name of the kind
    settings       items: in a row | as bullets; keywords_label: Text?
    body           one variant per kind:
      prose        summary, text block
      entries      experience, education, projects, certifications, publications,
                   volunteering, awards
                   entry: title, organization, place, description: Text; dates; link;
                          own_links (optional): per language, the link shown in place of `link`;
                          bullets[] { id, text }, keywords[] { id, text }
      skill_groups skills: groups[] { id, label, skills[] { id, name } }
      languages    languages: items[] { id, language, level }
      items        list of items: items[] { id, text }
  versions[]
  created, modified
```

Photo and source files are plain names (no path separators); the bytes live in
`assets/<resume id>/` next to the resume file, managed by `rg_store`. A photo file is named after
its content, so replacing or removing the photo never deletes a file: undo, redo and restoring a
saved state find it again. When the history is pruned, `rg_store` deletes the photo files that
neither the resume nor any snapshot left names (a resume with no photo file, or only the one it
shows, is not read further).

Dates: `start` is a year or year-month or empty; `end` is empty, a date or "present"; start must
not be after end.

## Versions

```
Version
  id, name                 "Senior", "Platform · Stripe"
  excluded                 ids hidden in this version: sections, entries, bullets, skill groups,
                           contacts and the contact block
  overrides                FieldRef → Text, the version's own texts (its headline is an override
                           of header.headline)
  design                   theme, accent (theme default | violet | blue | teal | orange | custom
                           hex), page (A4 | US Letter), density (regular | compact), font
                           (theme default | family), fit to one page, photo visible,
                           date style (optional: Mar 2021 | March 2021 | 03/2021 | 2021-03;
                           absent means Mar 2021, so older files read unchanged)
  job                      optional job post text and ignored keywords
```

- Content is shared; a version filters and overrides it.
- A new version starts from everything, from another version (exclusions, overrides and design
  copied) or blank (everything excluded).
- Content added while a version is open is included in that version only (`ops::insert_in_version`
  adds the node and excludes it from the other versions).
- A node shows on a page when neither its version excludes it nor its language leaves it out
  (`languages.hidden`). The same kinds of nodes can be hidden either way.

## Resolving a version

`resolve(resume, version, lang)` returns the included content in order. Each text is looked up as:
the version's own text in `lang`, the shared text in `lang`, then the same two in the primary
language; only the last case is marked as a fallback (untranslated). Overrides do not carry across
languages. `untranslated_fields` lists the fields that fell back. An entry's link is the language's
own, else the shared one.

## Ops

All changes are ops. `apply(resume, op)` validates, applies and returns the inverse op, or returns
an error and leaves the document unchanged.

| Op | Effect |
|---|---|
| `SetText { field, lang, scope, value }` | shared text or a version's own text; `None` removes it |
| `SetValue { node, value }` | dates, entry link (shared, or a language's own), contact values, photo, items display, resume name, exported languages |
| `Insert { parent, index, node }` | add a section, entry, bullet, keyword, group, skill, language item, item or contact |
| `Remove { node }` | delete a node with its children and its references in versions |
| `Move { node, parent, index }` | reorder |
| `SetIncluded { version, node, included }` | hide or show in a version |
| `SetShownInLanguage { lang, node, shown }` | leave out of a language in every version, or show there again |
| `SetVersion { version, patch }` | name and design settings, job |
| `CreateVersion`, `RemoveVersion` | version lifecycle |
| `AddLanguage { index }`, `RemoveLanguage`, `SetPrimaryLanguage` | languages; removing a language drops its strings and own links |
| `Sequence { ops }` | several ops applied all or nothing; inverses of compound changes use it |

Ops do not change `modified`; the store stamps it when writing.

`History` groups ops into undo steps: a group applies all or nothing, consecutive groups with the
same coalesce key (typing in one field) form one step, a new group clears redo.

Agents' `propose_changes` maps its typed changes (`set_field`, `set_dates`, `add_entry`,
`add_bullet`, `add_item`, `add_section`, `set_section_display`, `add_contact`, `set_contact`,
`remove`, `move`, `hide_in_version`, `show_in_version`, `hide_in_language`, `show_in_language`,
`create_version`, `rename_version`, `move_version`, `remove_version`, `set_job_post`,
`set_design`, `use_shared_text`, `add_language`, `remove_language`, `set_primary_language`,
`rename_resume`) to these ops through the editor's
intents, so they are validated the same way; a location contact is a `text` contact to agents,
as the contact popover calls it, and `set_field` takes the field names `get_resume` gives (a
name the node lacks is refused with the ones it has);
`set_design` runs the Design tab's design change and then, for its theme adjustments, the
Customize panel's, so the version gets the same customized theme the panel would give it. A
change may name its own language, so one proposal can carry several translations. Ids of new
nodes are drawn while planning, so the ops a person accepts create exactly the ids the agent was
told, and a later change can address an earlier change's node by its `ref`; a proposal keeps its
refs, so changes appended to it later can too.

## Validation

`validate` checks structure: unique ids, plain asset file names, body matching the section kind, version references and
overrides pointing at existing nodes and fields, what languages leave out pointing at nodes
that can be hidden, date order, language lists, accent colors.
Content rules that block export (no name, no sections in the version, invalid links) belong to the
screening check.

## Input parsing

Agents send dates as text; the editor only picks them. `parse_date` accepts "mar 21", "Mar 2021", "march 2021", "3/21", "3/2021", "03.2021", "2021-03",
"2021", and "now", "present" or "today" for an ongoing end. A two-digit year up to five years after
the current one is in the 2000s, otherwise in the 1900s.

## File format

One JSON file per resume, UTF-8, pretty-printed with a stable key order, ending with a newline.
Images are separate files in `assets/<resume id>/`. `schema_version` starts at
1; each format change adds a migration from the previous version, tested on fixture files.

A JSON copy (the export for moving or backup) is the same document with the photo's picture
inside it: `header.photo.data`, the stored JPEG in base64, after `media_type`. Stored files never
have it; a file read as a resume that has it loses the bytes and keeps the reference. Opening a
JSON copy takes the picture out before the document is read, runs it through the same
normalization as a chosen picture, stores it under its own content name and points the header at
it; a copy whose photo has no usable picture is opened without the photo.

The sample resume (`fixtures/alex-morgan.json`) is generated from `rg_model::fixtures`
(`RG_UPDATE_FIXTURES=1 cargo test -p rg_model fixture_file` writes it again) and is shared by the
tests of the crates.
