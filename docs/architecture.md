# Architecture

## Overview

The application is a Flutter desktop UI on top of a Rust core.

- **Rust core** owns the domain: the document model and its operations, undo, persistence,
  history, page layout, PDF and text export, import parsers, the screening check and the MCP
  server. It is UI-agnostic and fully testable without Flutter.
- **Flutter** owns presentation and input: windows, the design system, screens, overlays,
  keyboard and IME handling, and painting the page that the core lays out.
- **flutter_rust_bridge** (v2) connects them. The bridge surface is a thin crate; no domain logic
  lives in it.

Decision records are in [decisions/](decisions/).

```
┌──────────────────────────── Flutter (Dart) ───────────────────────────┐
│ apps/desktop        screens, routing, window shell, controllers        │
│ packages/rg_ui      design system: tokens, icons, components           │
│ packages/rg_page    page painter, hit-testing glue, text input client  │
└───────────────▲───────────────────────────────────┬───────────────────┘
                │ snapshots, scenes, events (streams) │ commands (ops)
┌───────────────┴──────────── rg_bridge (FFI) ───────▼──────────────────┐
├──────────────────────────────── Rust core ────────────────────────────┤
│ rg_model   schema, ids, localized text, versions, ops, validation, undo│
│ rg_store   files, autosave, history snapshots, trash, backups, watcher │
│ rg_theme   resume theme tokens and layout switches                     │
│ rg_fonts   bundled fonts: registry, matching, fallback, outlines       │
│ rg_layout  text shaping, line breaking, pagination → Scene + HitMap    │
│ rg_export  Scene → PDF (krilla); plain text; ZIP; JSON                 │
│ rg_check   screening score, hints, keyword match                       │
│ rg_import  PDF / DOCX / text / LinkedIn ZIP / JSON → draft + doubts    │
│ rg_mcp     MCP tools, proposal protocol, local socket                  │
│ rg_cli     `resume-generator mcp` stdio bridge, developer commands     │
└───────────────────────────────────────────────────────────────────────┘
```

## Repository layout

```
AGENTS.md            rules for contributors and coding agents
docs/                product, architecture, design system, testing, roadmap, decisions
core/                Cargo workspace (crates/rg_*)
packages/rg_ui/      Dart package: design system, no application logic
packages/rg_page/    Dart package: page rendering and on-page editing primitives
apps/gallery/        Flutter app that shows every rg_ui component in every state
apps/desktop/        the application
```

The Dart side is a pub workspace (root `pubspec.yaml`). Dependencies point one way:
`apps/* → rg_page → rg_ui`. `rg_ui` depends only on Flutter and its asset/SVG support.

## Page pipeline

Screen and PDF use one layout so they cannot drift.

1. **Resolve.** `rg_model` turns (document, version, language) into a `ResolvedResume`: included
   sections and entries in order, version overrides applied, the language chosen, and for every
   text a `FieldRef` (stable node id + field kind) and a flag for missing translations.
2. **Lay out.** `rg_layout::Layouter::layout(resume, theme, page, options)` returns an
   `rg_scene::Document` and a `LayoutReport` (pages, words, fit result, fields wider than their
   line). Units are PDF points, the origin is the page's top-left corner. The `Document` holds:
   - pages: display lists of `Text` runs (font id, size, color, glyph ids at absolute positions,
     clusters as byte ranges of the run text, ascent and descent of the line box, and a
     `TextSource` naming the field or value and the byte range it shows, `generated` for default
     titles and formatted dates), `Rect`, `Line`, `Ellipse` (a stroke has an optional dash
     pattern of on and off lengths) and `Link` (paints nothing);
   - the structure tree: `Section` per block (header: H1, headline P, contacts P; sections: H2,
     entries as Sections with H3, P, List, P; prose, skills and languages as P or List). A node's
     `children` are `StructChild::Item` and `StructChild::Node` interleaved in reading order, so
     a node can show its own text between its child nodes. The contacts P and the languages P
     alternate a `Span` per item with the `Artifact` of the separator between two items; an
     entry's H3 reads title run, separator artifact, organization run, then a `Span` with the
     dates, in every section. Every decoration
     (rules, fills, chips, cards, timeline, separators, vector bullets) is an `Artifact`, a
     separator at its reading position. `rg_scene::hit` maps points to text offsets and back from
     the runs alone.

   Text is shaped and broken into lines by `parley` over the bundled fonts only: every file is
   registered under its own family name, characters a file lacks are set in its `rg_fonts`
   fallback, ligatures are off (also in PT Sans, which has them), there is no hyphenation. A word
   gap keeps the font's own width: tight letter spacing and kerning pairs with a space do not
   narrow it, because geometry-based extractors read a gap under about a fifth of an em as no
   space. Blocks are built as a flow of pieces
   (one per line of text, the header as one), then paginated: a heading never ends a page, an
   entry's head stays with its first line, bullets move individually, a paragraph splits with at
   least two lines on each side when it can; cards and timelines are cut at page breaks. Contacts
   and languages wrap only between items, the separator staying at the end of the line. Page two
   and later have no header. With `fit_to_one_page`, layout binary-searches the spacing scale and
   then the font scale (bounds in `Theme::fit`) and reports `fit: Some(false)` with the smallest
   layout when the content still does not fit. A `Layouter` keeps the font context between calls;
   laying out the sample resume takes about 0.4 ms in release. `rg_raster` renders a page with
   `tiny-skia` for library thumbnails and for comparing layout with the design in tests.
3. **Paint.** `packages/rg_page` reads the scene JSON into immutable Dart models (`SceneDocument`,
   `ScenePage`, `SceneItem`) and `ScenePagePainter` draws a page from glyph outlines supplied by a
   `GlyphOutlineSource` (`rg_fonts::outline` through the bridge in the app, recorded JSON in
   tests): each glyph path is scaled by `size / units_per_em`, flipped and placed at
   `(glyph.x, origin.y + dy)`. Paths are cached per (font, glyph); a page is recorded into a
   `ui.Picture` once and replayed until the page changes. `RgPageView` shows a page at a zoom
   (1 pt = 4/3 logical px at 100 %, so A4 is 794 px wide, as in the design) over the page shadow.
   The structure tree is not read by Dart yet.
4. **Export.** `rg_export` writes the same `Scene` with `krilla`: identical glyph ids and positions,
   embedded font subsets, real text (ToUnicode from source ranges), link annotations and tags from
   the `StructureTree`. Plain text export walks the `StructureTree` in reading order.

Invariant: every scene item kind is handled by both the painter and the PDF writer; the Rust match
over item kinds has no wildcard arm.

Every change lays out the whole resume again; the sample resume takes under 1 ms in a release
build (budget: 8 ms per keystroke for a two-page resume on a mid-range laptop).

### Export

`rg_export` has two entry points over a laid-out `rg_scene::Document`: `pdf(&document,
&PdfOptions { clickable_links, embed_structured_data })` and `plain_text(&document)`.

- **Glyphs.** `krilla` is driven at glyph level: the scene's glyph ids, absolute positions and
  clusters go in unchanged (nothing is shaped again), and the cluster text of every glyph feeds
  the font's `ToUnicode` map. Fonts are the bundled files, embedded as subsets (CID TrueType; no
  Type 3). Rectangles with radius, lines and ellipses are paths.
- **Order.** On each page the shapes are drawn first, in scene order, then all text runs in
  structure order, then the links. Text under an artifact node (separators, bullets) is written
  too, as `/Artifact` marked content, at its place between the items it separates. The content
  stream therefore reads in structure order even where the layout draws something out of reading
  order. A shape that must paint over text is not supported. A glyph
  pair whose distance differs from the font's advance by a tenth of an em or more (strong
  kerning) is written as two text objects, each at its exact position, because `pypdf` takes
  such a number inside a `TJ` array for a word gap ("T erraform").
- **Tags.** The structure tree becomes tagged PDF: `Document`, `Sect`, `H1`-`H3` (with titles), `P`,
  `L`/`LI`/`Lbl`/`LBody`, `Span`, and `Link` for a link annotation with the text it covers.
  Artifact nodes and shapes the structure does not mention are marked as artifacts and left out
  of the tree. Bookmarks come from H1 and H2. Title, author and language are in the info
  dictionary, the catalog and, with `embed_structured_data`, the XMP packet. That option also
  turns on the PDF/UA-1 declaration and krilla's PDF/UA-1 validation, which the writer satisfies for any valid scene
  (krilla requires a title, an outline, tagged annotations and XMP; the writer supplies them).
  Nothing else is embedded: research found no evidence that a parser reads more than the text
  layer, so there is no JSON Resume attachment and no hidden fields.
- **Plain text.** The text follows the "What a parser receives" dialog: one line per block;
  runs that a separator artifact divides (title and organization) are joined with `", "` and the
  spans after them (the dates of an entry) with `" | "`; the contacts are two lines, location,
  email and phone, then the links (runs whose value is a link), each joined with `" | "`; the
  en dash of a date range is a hyphen; bullets as `- `; a blank line before each section
  heading; artifact nodes skipped. Heading case is the case of the run text; nothing is
  upper-cased again, so a theme that draws headings in capitals gets capitals.

Extraction checks, all on hand-built scenes (no dependency on `rg_layout`):

1. `rg_export/tests/pdf.rs` reads the written file back with `lopdf` and asserts: every font has
   a `ToUnicode` map, is embedded and is not Type 3; extracted text has no U+FFFD, private-use or
   ligature code points; extracted text order equals the plain-text order; glyph positions in
   the content stream equal the scene's; the file is tagged (`MarkInfo`, `StructTreeRoot`,
   `Lang`); metadata, links and size.
2. `tools/ats-check` runs pdftotext (`-layout`, `-raw`), pdfminer.six, pdfplumber, PyMuPDF and pypdf
   and checks name on the first line, email, phone and LinkedIn as clean tokens, headings as whole
   words, headings and entries in order, dates between their title and the next entry, clean
   characters, and `pdffonts` (`uni=yes`). It runs from the ignored `rg_export` test
   `ats_check`, which writes variants of a risky design to `target/ats/`.

What the extractors showed (writer: krilla 0.8.2, fixture in `rg_export/tests/common`):

- A letter-spaced uppercase heading (1.2 pt at 11.6 pt, 0.1 em) is read correctly by every
  extractor except `pdfminer.six`, which returns "S U M M A R Y". pdfminer inserts a space once
  the gap exceeds about 10% of the glyph width: 1.15 pt passes, 1.2 pt fails. A theme with
  heading letter spacing up to about 0.095 em is safe; the design's maximum is 0.08 em. Wrapping the heading in marked content with
  `/ActualText` does not help: pdfminer ignores it, and `pdftotext -layout` then moves the
  headings to the end of the page, so it is not used.
- A date column drawn left of the title on the title's own line is read in stream order by
  `pdftotext -raw` and PyMuPDF, and in visual order (dates, then title, on one line) by
  `pdftotext -layout`, pdfminer.six and pdfplumber; pypdf glues them ("LogisticsMar 2021").
  With the dates in the left column on the line below the title every extractor but
  `pdfminer.six` reads title then dates. pdfminer orders text boxes by their corner coordinates
  and puts the box in the left column first, however the writer orders the stream, so the writer
  cannot fix it. The design therefore has no theme with a column of dates beside indented
  content: themes have one column, the dates on the title's line at the right (read after the
  title by every extractor).
- Word gaps and glyphs: `pdftotext -raw` reads a gap narrower than about a fifth of an em as no
  space ("AlexMorgan", "Berlin,Germany"), so layout keeps word gaps at the font's width;
  `pypdf` drops the second letter of a ligature glyph ("Airfow"), so ligatures are off in the
  shaper (`parley` reads the CSS syntax `"liga" 0`; `liga=0` is silently ignored).
- Contacts on one line with a "  ·  " separator, white text on a dark filled rectangle, and
  timeline dots and rails as vector paths pass in every extractor.
- Ligature glyphs (`fi`, `fl`) extract as letters; no extractor returns U+FB01.

### Themes

A theme is data (`rg_theme`): `Theme { id, name, tokens, layout }`. Layout reads it and has no
design constants of its own.

- **Tokens**, in PDF points (design pixels × 0.75): colors (`#RRGGBB[AA]`), the face of every text
  role (family, weight, italic: always an exact bundled file), sizes, letter spacing, line heights
  (multiples of the size; other text uses the font's own), spacing (margins, section, entry,
  heading and bullet gaps, and `entry_separation`, the extra space above every entry after the
  first), and the numbers of the header, headings and entries (rule widths,
  paddings, radii, timeline dot, bullet indent).
- **Layout switches**: heading style (`rule`, `plain`, `bar`, `chip`, `centered`), letter case of
  headings, name and headline, header layout (`left`, `centered`, `block` on a filled block), header
  rule (`none`, `bottom`, `left`), entry style (`plain`,
  `timeline`, `card`), bullet glyph, and the separators between contacts, languages, skills and
  skill labels.
- **Built-in themes** (13) are generated from the design file's "Resume theme" variables and
  component variants by `design/tools/export_themes.py` into `rg_theme/themes/*.json` and embedded;
  they are committed as source. Tokens that a theme's own style does not use (card, timeline,
  chip) carry the value of the variant that does, so any theme can be switched to
  that style.
- **Adapting**: `Theme::customized` applies the Customize panel (heading style Rule | Caps |
  Standard | Chip, dates, bullet, section gap, line height). `with_accent` replaces the tokens
  listed in `tokens.accent_roles` (those that equal the accent in the design, and tints of it for
  rules and fills). `with_density(Compact)` scales sizes, side margins, section and entry gaps by
  the ratio of the built-in Compact theme to Standard. `with_font_family` swaps the family and
  snaps weights to the nearest file. A theme saves to and loads from a versioned file
  (`to_file_json`, `from_file_json`) and is validated on load.

Resume fonts (`rg_fonts`) are bundled and embedded (SIL OFL): Arimo, Gelasio, PT Sans, PT Serif,
Cousine; Inter is bundled too (interface and some themes). Design font names map to bundled
families: Arial → Arimo, Georgia → Gelasio, Trebuchet MS → PT Sans, Menlo → Cousine, Helvetica
Neue → Arimo. `rg_fonts` holds the font table (`FontId` numbers are part of the scene format),
CSS-style face matching, per-glyph fallback (serif → PT Serif, sans → Arimo, mono → Cousine; so
Cyrillic in Gelasio is set in PT Serif), glyph outlines and line metrics via `skrifa`.

Font sizes come from the theme. "Fit to one page" searches spacing and font scale within bounds
set by the theme.

### Screening check

`rg_check` reads a `Resume`, a version and a language and never changes them; changes come back
as ops. It depends on `rg_model` only (layout facts are passed in as plain values).

- `check(resume, version, lang)` returns a `CheckReport { score, ready, errors, hints, passes }`
  of `Finding { rule, title, detail, targets }`; a target is a `FieldRef` or a `NodeId` that the
  "Open" button jumps to. `check_at` takes the date, for tests. Errors block the PDF: no name, no
  sections in the version, an invalid email, phone (not parseable by `phonenumber`) or link.
  Hints never block: no email, phone without country code, no LinkedIn, no headline, bullets
  without numbers, skills that no bullet backs, missing, mixed or future dates, entries not newest
  first, overlapping jobs, empty sections, untranslated texts, a photo, very long bullets. Every
  rule's reason is documented on `Rule`; the weights are `Rule::weight`.
- Score: 100 minus the hints' weights (at most 35), capped at `60 - 3 * errors` when there are
  errors; passes add nothing (`score_for`).
- `check_layout(&mut report, &LayoutFacts { pages, overflowing_fields })` adds the page-count and
  overflow hints from `rg_layout::LayoutReport` and rescores; the facts are two fields, so the
  check does not link the layout crate.
- `match_job(job_text, resume, version, lang)` extracts keywords from the embedded vocabulary
  (`data/vocabulary.txt`: terms with category and aliases; case, punctuation and plural endings
  ignored; short names such as "Go" need their exact case) and sorts them into in the version,
  only in hidden content (with the entry's name), missing and ignored (`job.ignored_keywords`),
  plus which words of the job title the headline lacks. `fit_to_job(resume, version, &match)`
  returns `SetIncluded { included: false }` ops for bullets without a keyword and keeps at least
  one bullet per entry; the caller applies them as one undo group.
  `search_vocabulary(prefix, limit)` serves tag suggestions and the MCP tool of that name.
- The plain text "What a parser receives" stays in `rg_export`.

### Import

`rg_import::import(source, ids, options)` turns a PDF with a text layer, a DOCX, pasted text, a
LinkedIn data ZIP (Profile, Positions, Education, Skills, and Languages and Certifications when
present) or a JSON backup (`rg_store::migrate`, then `validate`) into an `ImportDraft`: a valid
resume in one detected language (en, de, ru) with one version "Main" that includes everything, a
review (a summary line and OK or Check for name, headline, contacts and every section), the lines
that fit nowhere (`notes`) and the original file for the store. `recognize(text)` is the pure
counter of the paste dialog.

- **PDF.** `lopdf` parses the file; an own interpreter of content streams (text state, `cm`,
  form XObjects) reports every character with position, width, size and weight, decoded through
  the font's `ToUnicode` map or encoding. Glyphs become rows by baseline, words by gaps (a fifth of
  an em), a gap of an em stays a tab (the dates at the right), a gutter that few rows cross and
  that has long text on both sides (not right-aligned dates) makes columns. No pictures are read:
  a PDF without text is `ImportError::NoTextLayer`.
- **DOCX.** `zip` and `quick-xml` read `word/document.xml` and `word/styles.xml`: heading, title
  and list styles (also by `basedOn`) and numbering give hints; tabs are wide gaps.
- **Text parser** (one for all text sources): headings in en, de, ru with synonyms split sections;
  the header holds name, headline and contacts (email, link, phone through `phonenumber`);
  entries start at a line with dates (`Mar 2021 - Present`, `03/2021 - now`, `2012 - 2016`, dates
  alone above or below the title lines), followed by place, link, description, bullets and a
  keywords line; skills, languages with levels, lists and prose have their own readers.
- **Doubts** (`Doubt { target, kind, message, detail, suggestion }`): ambiguous dates (two-digit
  years), dates in the wrong order (swapped), jobs and schools without dates, skills in one long
  list (a proposed grouping from a built-in vocabulary), unmatched lines (never make a row Check),
  a missing name. `ImportDraft::resolve` applies a `Resolution` as `rg_model` ops.
- **Steps** for the reading screen: `ImportStep::{ReadText, FindSectionsAndDates, CheckContacts}`
  through `import_with_progress`.

## Editing model

- The core holds one `Session` per open resume: the document, the undo stack, the current version
  and language. The UI never mutates documents; it sends **ops** (`rg_model::Op`). The same op set
  is used by the editor, import and agent proposals.
- Ops are validated, applied and inverted by the core. Undo groups: a typing burst in one field is
  one group; a structural action is one group; accepting an agent proposal is one group.
- After each applied group the core emits a `SessionUpdate` (changed document parts, new layout
  for affected pages, save status). Dart state is derived from these updates.
- **Text input.** The page editor in `rg_page` implements a `DeltaTextInputClient` for the active
  field. It keeps a `TextEditingValue` mirror for IME composition, sends `SetText` ops, and draws
  caret, selection and composing underline from rectangles computed from the `HitMap`.
- **Structural keys** (Return, Backspace on empty, ⌥↑/⌥↓, multi-line paste, ⌘D, ⌘⌫) map to ops
  in one keymap table; the same table feeds the shortcuts dialog and tooltips.
- **Pickers** (dates, tags, phone, places, languages) are Flutter popovers anchored to field
  rectangles; parsing and formatting live in the core (`rg_model::input`: dates, phone via the
  `phonenumber` crate).

## Persistence

- The data folder is chosen by the application (default per platform from the `directories`
  crate, changeable in Settings) and passed to `rg_store::Store::open`. Layout:
  `<slug>.json` (one file per resume, named after it, for example `data-engineer.json`),
  `assets/<resume id>/` (photo, kept original), `history/<resume id>/` (snapshots),
  `trash/<resume id>/`, `index.json` (resume id to file name, rebuilt by scanning).
  `settings.json` is not part of the store.
- Each resume file carries `schema_version`; migrations are pure functions on the JSON value
  (`rg_store::migrate`), tested on fixtures.
- Autosave: changes are written within one second, atomically (temporary file, fsync, rename).
- Save status: Saved; Saving (shown only after 400 ms); Unsaved (a field holds a value that cannot
  be stored); Could not save (with retry and folder choice); Changed elsewhere (file watcher and
  content hash; the user picks which copy stays, the other goes to history).
- A save names the revision (BLAKE3 hash of the file) it is based on; if the file changed, the
  store refuses and returns the disk copy, and the copy the user does not keep goes to history.
- History snapshots are full documents, gzip-compressed, kept 90 days. Restoring over a damaged
  file keeps its bytes in the history folder for the same period. Trash keeps resumes 30 days.
- Backups are ZIP files of the data folder (without the trash) in a folder the user chooses.
- Autosave timing, the file watcher and the save status live in the session layer; `rg_store`
  only reads and writes.

## Agents (MCP)

- `rg_mcp` implements the MCP tools listed in [product.md](product.md) with the `rmcp` crate.
- The running app listens on a local socket (Unix domain socket / Windows named pipe) only while
  the agent server is on. `resume-generator mcp` is a stdio process launched by the agent; it
  forwards MCP messages to that socket.
- `propose_changes` produces a `Proposal` (list of ops with ids). In "ask first" mode the editor
  shows it as an inline diff; accepted ops are applied as one undo group with one history snapshot.
  In read-only mode write tools return an error.

## Flutter application structure

- State: `flutter_riverpod`. Providers wrap bridge streams (sessions, library, settings); widgets
  read providers; controllers translate user intent into ops. The UI kit is stateless with respect
  to the application: components take values and callbacks.
- Feature folders under `apps/desktop/lib/features/` (library, editor, inspector, import,
  settings, onboarding, fill_form, agents), each with `view/`, `controller/` and widgets; shared
  shell pieces (title bar, status bar, overlays host, command palette) under `lib/shell/`.
- Windows: the main window uses a hidden native title bar (`window_manager`); the Fill a form
  window is a separate always-on-top window.
- Shortcuts: one keymap definition maps ⌘ to Ctrl and ⌥ to Alt on Windows and Linux; `Kbd`
  renders the platform's key set.

## Session

`rg_session` is the application layer under the bridge. It has no FFI and no UI code; the bridge only
forwards calls, and everything here is tested with temp folders and a test clock.

- **Workspace** is the data folder: the library (resumes newest first, each version with its
  screening score; damaged files as the store reports them), create blank (name, language, one
  version "Main") or from an import draft, duplicate, rename, trash, restore, storage numbers,
  saved states of a resume that cannot be opened, and `open_session`.
- **Session** is one open resume: the document, `rg_model::History`, the open version and
  language, the store revision. An `Intent` (set text, dates, contacts, insert, remove, move,
  hide or show, design, versions, languages, job post, fit to the job, agent proposal) becomes ops,
  is applied as one undo group with a label ("Move section", "Typing") and returns a `Change`
  (document revision, what to recompute, created ids, undo and redo labels). Typing in one field
  and in one contact, job post or version name coalesces; accent dragging too. New content goes
  through `ops::insert_in_version`. A date that is not a date stays a draft outside the document
  and the status reads "Unsaved changes" until it is valid. An agent proposal takes a snapshot of
  the state before it ("5 of 6 changes from Claude Code") only after the whole group is known to
  apply. Restoring a state is the ops that replace the content, so it is one undo step; the state
  it replaces is snapshotted first.
- **Autosave** is a state machine driven by the caller's clock. A change makes the document dirty;
  a save is due when the last change is 300 ms old or the first unsaved one is 1 s old. `begin_save`
  hands out a `SaveJob` that can run on another thread, `finish_save` takes its report; the
  status is derived from the start time (`Saving` once a save has run for 400 ms). A failed save
  shows "Could not save" and is not repeated until something changes or the user retries. A
  conflict (found by a save or by `check_disk`, for the file watcher) stops saving until
  `resolve_keep_mine` or `resolve_take_disk`; with nothing unsaved a changed file is simply reloaded.
- **Derived views** (`page`, `check`, `keyword_match`, `outline`, `included_tree`, `untranslated`,
  `status_bar`) are computed lazily and cached per document revision, version and language; the
  page applies the version's theme, accent, density, font and fit to one page through
  `rg_theme`. Scores of the other versions in the outline are laid out and checked the same way, so
  they equal the library's. One font context is shared by all sessions of a workspace.
- **Exports** (PDF, ZIP of every version in every exported language, plain text, JSON) first keep
  a "Before an export" snapshot. A PDF or ZIP is refused while the check has errors. File names
  come from the Settings template and are made safe for every file system.

## Testing

See [testing.md](testing.md).
