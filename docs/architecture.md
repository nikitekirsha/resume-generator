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
2. **Lay out.** `rg_layout` takes the resolved resume, a `Theme` and a `PageSetup` (A4 or US
   Letter) and produces a `Layout`:
   - `Scene` per page: a display list of `GlyphRun` (font id, size, color, glyph ids with
     positions, source text range), `Rect` (fill, stroke, radius), `Line`, `Ellipse`, `Link`
     (rect + URL);
   - `StructureTree`: headings, paragraphs, lists and list items referencing scene items, used for
     PDF tags and reading order;
   - `HitMap`: for every `FieldRef`, its glyph clusters with positions, so the UI can map a point
     to a text offset and an offset to a caret rectangle and selection rectangles.
   Text is shaped and broken into lines with `parley` over bundled font files; glyph outlines and
   metrics come from `skrifa`. Units are PDF points; the origin is the page's top-left corner.
3. **Paint.** `rg_page` draws a `Scene` with a `CustomPainter`. Glyph outlines are requested from
   the core once per (font, glyph id) and cached as `ui.Path`; each page is recorded into a
   `ui.Picture` and re-recorded only when its scene changes. At 100% zoom one point is 4/3 logical
   pixels, so an A4 page is 794 logical pixels wide, as in the design.
4. **Export.** `rg_export` writes the same `Scene` with `krilla`: identical glyph ids and positions,
   embedded font subsets, real text (ToUnicode from source ranges), link annotations and tags from
   the `StructureTree`. Plain text export walks the `StructureTree` in reading order.

Invariant: every scene item kind is handled by both the painter and the PDF writer; the Rust match
over item kinds has no wildcard arm.

Layout is incremental per section: an edit re-lays out the changed section and repaginates from
there. Target: under 8 ms per keystroke for a two-page resume on a mid-range laptop.

### Themes

A theme is data (`rg_theme`): `Theme { id, name, tokens, layout }`. Layout reads it and has no
design constants of its own.

- **Tokens**, in PDF points (design pixels × 0.75): colors (`#RRGGBB[AA]`), the face of every text
  role (family, weight, italic: always an exact bundled file), sizes, letter spacing, line heights
  (multiples of the size; other text uses the font's own), spacing (margins, section, entry,
  heading and bullet gaps, and `entry_separation`, the extra space above every entry after the
  first), and the numbers of the header, headings and entries (rule widths,
  paddings, radii, timeline dot, dates column, bullet indent).
- **Layout switches**: heading style (`rule`, `plain`, `bar`, `chip`, `centered`), letter case of
  headings, name and headline, header layout (`left`, `centered`, `block` on a filled block), header
  rule (`none`, `bottom`, `left`), dates (`right` or in a `left` column), entry style (`plain`,
  `timeline`, `card`), bullet glyph, and the separators between contacts, languages, skills and
  skill labels.
- **Built-in themes** (14) are generated from the design file's "Resume theme" variables and
  component variants by `design/tools/export_themes.py` into `rg_theme/themes/*.json` and embedded;
  they are committed as source. Tokens that a theme's own style does not use (card, timeline,
  chip, dates column) carry the value of the variant that does, so any theme can be switched to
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

## Testing

See [testing.md](testing.md).
