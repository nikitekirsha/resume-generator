# Core model

The document model of `rg_model`. It is the schema of the resume file, the input of layout and the
target of every op (editor, import, agents).

## Identifiers

Every addressable node (section, entry, bullet, skill group, skill, language item, contact,
version) has a `NodeId`: a short random string, unique within the document and stable for its
lifetime. Ids are never reused after deletion. Agents and history refer to nodes by id.

A text field is addressed by `FieldRef { node: NodeId, field: FieldKind }`, for example
`(entry_7f3k, Title)` or `(bullet_q2m9, Text)`.

## Localized text

`Text` maps language tags (BCP 47, e.g. `en`, `de`) to strings. A missing language means
"not translated"; layout falls back to the primary language and marks the field for the
untranslated banner and the check.

## Document

```
Resume
  schema_version
  id, name                       name is the library title ("Data engineer")
  languages                      primary, others, which ones are exported
  header                         name: Text, headline: Text, photo: optional image
  contacts[]                     kind (location, email, phone, link: linkedin | github | website | other), value
  sections[]                     order is shared by all versions
    id, kind, title: Text?       title defaults to the localized name of the kind
    body:
      Text                       summary and other prose sections
      Entries[]                  experience, education, projects, custom lists
        title, organization, place, description: Text
        dates: DateRange         start and end as year or year-month; end can be "present"
        bullets[]: { id, text: Text }
        keywords[]               tags
        link?
      SkillGroups[]              { id, label: Text, items[]: tag }, display: in a row | as bullets,
                                 label shown before the items or not
      Languages[]                { id, language: Text, level: Text }
  versions[]
  created, modified
```

## Versions

```
Version
  id, name                       "Senior", "Platform · Stripe"
  excluded: set of NodeId        sections, entries, bullets, groups, contacts hidden in this version
  overrides: FieldRef → Text     "own text" of this version
  headline override              each version can have its own title
  design: theme id or custom theme, accent, page size (A4 | US Letter), density, font,
          fit to one page, photo visible
  job: optional job post text, ignored keywords
```

- Content is shared; a version only filters and overrides.
- A new version starts from everything (nothing excluded), from another version (its exclusions,
  overrides and design copied) or blank (everything excluded).
- New content created while a version is active is included in that version and excluded from the
  other versions, so tailored versions do not change unexpectedly.
- Removing an override returns the field to the shared text.

## Ops

All changes are ops. Each op validates against the current document, applies, and returns its
inverse.

| Op | Effect |
|---|---|
| `SetText { field, lang, scope }` | set shared text or a version's own text |
| `SetValue { node, value }` | dates, contact values, tags, levels, photo |
| `Insert { parent, index, node }` | add a section, entry, bullet, group, item or contact |
| `Remove { node }` | delete a node and its children |
| `Move { node, parent, index }` | reorder |
| `SetIncluded { version, node, included }` | hide or show in a version |
| `SetVersion { version, patch }` | name, headline, design settings, job |
| `CreateVersion`, `RemoveVersion` | version lifecycle |
| `AddLanguage`, `RemoveLanguage`, `SetPrimaryLanguage` | languages |

Agents' `propose_changes` maps its typed operations (`set_field`, `add_entry`, `move`,
`hide_in_version`, `create_version`, `set_theme`) to these ops. A proposal item carries a short
title and reason shown in the review popover.

## Validation

Hard errors (block export): no name, no sections in the version, invalid links. Values that cannot
be stored (a date that is not a date) stay in the editor as an unsaved draft and set the save
status to "Unsaved changes"; they never reach the document.

## File format

One JSON file per resume, UTF-8, keys in a stable order so files diff cleanly. `schema_version`
starts at 1; each change to the format adds a migration from the previous version, tested on
fixture files.
