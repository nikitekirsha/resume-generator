# Architecture

## Overview

A Flutter desktop interface on top of a Rust core.

- **Rust core** owns the domain: the document model and its operations, undo, persistence,
  history, page layout, PDF and text export, import, the screening check and the MCP server. It
  knows nothing about the interface and is tested without Flutter.
- **Flutter** owns presentation and input: windows, components, screens, keyboard and IME, and
  painting the page the core lays out.
- **flutter_rust_bridge** (v2) connects them. `rg_bridge` converts types and forwards calls to
  `rg_session`; the generated bindings are committed (see `apps/desktop/README.md`). The app
  calls the core through a Dart interface (`ResumeCore`), so screens are tested with a fake.

Why this split: the resume page must look the same on screen and in the PDF, line and page breaks
included. One Rust layout engine produces a display list that Flutter paints and `krilla` writes
to PDF, so both use the same glyph ids and positions. Flutter draws every pixel itself, so the
interface looks the same on macOS, Windows and Linux.

```
┌──────────────────────────── Flutter (Dart) ───────────────────────────┐
│ apps/desktop        screens, window shell, Riverpod controllers        │
│ packages/rg_ui      tokens, icons, components                          │
│ packages/rg_page    page painter, hit-testing glue, text input client  │
└───────────────▲───────────────────────────────────┬───────────────────┘
                │ views, scene JSON, glyph outlines │ intents, undo, autosave tick
┌───────────────┴─ rg_bridge (flutter_rust_bridge) ─▼───────────────────┐
├──────────────────────────────── Rust core ────────────────────────────┤
│ rg_session library, open resume, intents, undo, autosave, views, export│
│ rg_model   schema, ids, localized text, versions, ops, validation, undo│
│ rg_store   files, autosave, history snapshots, trash, backups, watcher │
│ rg_theme   resume theme tokens and layout switches                     │
│ rg_fonts   bundled fonts: registry, matching, fallback, outlines       │
│ rg_layout  text shaping, line breaking, pagination → Scene + HitMap    │
│ rg_scene   laid-out pages, structure tree, hit testing                 │
│ rg_raster  page to PNG for library thumbnails                          │
│ rg_export  Scene → PDF (krilla); plain text; ZIP; JSON                 │
│ rg_check   screening score, hints, keyword match                       │
│ rg_import  PDF / DOCX / text / JSON → draft + doubts                   │
│ rg_mcp     MCP tools, local server, `resume-generator mcp` bridge      │
│ rg_update  release feed, package choice, checksums                     │
│ rg_i18n    interface texts of the core in the chosen language          │
└───────────────────────────────────────────────────────────────────────┘
```

The Dart side is a pub workspace (root `pubspec.yaml`). Dependencies point one way:
`apps/desktop → rg_page → rg_ui`.

## Page pipeline

1. **Resolve.** `rg_model` turns (document, version, language) into a `ResolvedResume`: included
   sections and entries in order, version overrides applied, every text tagged with the field it
   comes from and whether its translation is missing.
2. **Lay out.** `rg_layout` shapes text with `parley` over the bundled fonts only and paginates:
   a heading never ends a page, an entry's head stays with its first line, a paragraph keeps two
   lines on each side of a break. "Fit to one page" searches the spacing and font scale within
   the theme's bounds. The result is an `rg_scene::Document`: per page a display list (text runs
   with glyph ids at absolute positions and the source range they show, rectangles, lines,
   ellipses, links) and a structure tree (sections, headings, paragraphs, lists) in reading
   order. Every change lays out the whole resume again, in well under a millisecond in release.
3. **Paint.** `rg_page` parses the scene and draws it from glyph outlines that the core supplies
   (`rg_fonts` via `skrifa`), cached per glyph and recorded into a picture per page.
4. **Export.** `rg_export` writes the same scene with `krilla`: identical glyphs and positions,
   embedded font subsets, `ToUnicode` maps from the source ranges, link annotations, and tagged
   PDF from the structure tree (PDF/UA-1 when structured data is on). Plain text walks the
   structure tree.

Every scene item kind is handled by both the painter and the PDF writer.

### What screening software reads

The PDF is checked with pdftotext, pdfminer.six, pdfplumber, PyMuPDF and pypdf
(`tools/ats-check`). What that showed and what the writer does about it:

- The content stream is written in structure order, so text extracts in reading order even
  where the layout draws something out of order. Decorations are artifacts.
- A word gap keeps the font's own width: extractors read a gap under about a fifth of an em as
  no space ("AlexMorgan").
- Ligatures are off: pypdf drops the second letter of a ligature glyph ("Airfow").
- Strong kerning pairs are written as separate text objects: pypdf reads a large adjustment
  inside `TJ` as a word gap.
- Heading letter spacing stays under about 0.095 em: above that pdfminer reads "S U M M A R Y".
- Themes have one column with the dates on the title's line at the right. A date column beside
  the content is read in the wrong order by pdfminer whatever the stream order is.

## Themes and fonts

A theme is data (`rg_theme`): tokens in PDF points (colors, faces, sizes, spacing, rule widths,
radii) and layout switches (heading style, header layout, entry style, bullet glyph,
separators). Layout has no constants of its own. The built-in themes are JSON files in
`rg_theme/themes/`, embedded at build time. A version can adjust its theme (Customize panel,
accent, density, font); the result is stored in the version as a versioned custom theme file,
which can also be saved and imported.

Resume fonts are bundled and embedded: Arimo, Gelasio, PT Sans, PT Serif, Cousine and Inter.
`rg_fonts` matches faces, falls back per glyph (serif → PT Serif, sans → Arimo, mono → Cousine)
and serves outlines and metrics.

## Screening check

`rg_check` reads a resume, version and language and never changes them. Errors block the PDF
(no name, no sections, an invalid email, phone or link); hints lower the score (missing contacts,
bullets without numbers, date problems, untranslated texts, more than one page, and so on). Every
finding names the fields that "Open" jumps to. `match_job` compares a job post with the version
using an embedded vocabulary of terms and aliases; "Fit to the job" returns ops that hide bullets
without a matching keyword, applied as one undo step.

## Import

`rg_import` turns a PDF with a text layer, a DOCX, pasted text or a JSON backup into a draft
resume with one version and a list of doubts (ambiguous or swapped dates, entries without dates,
a long skills list with a proposed grouping, lines that fit nowhere). PDFs
are read by an own content stream interpreter over `lopdf`: characters with positions become
rows, words and columns. DOCX is read with `zip` and `quick-xml`. One text parser handles
headings in English, German and Russian, contacts (phones via `phonenumber`), entries, skills and
languages. The review screen settles the doubts through the core.

## Editing

- The core holds one `Session` per open resume: document, undo history, open version and
  language. The interface never changes a document; it sends intents that become ops
  (`rg_model::Op`), applied, validated and inverted by the core. The same ops serve the editor,
  import and agent proposals.
- Undo groups: a typing burst in one field, one structural action, one accepted proposal.
- Text is edited on the page itself. The core maps points to text positions and back
  (`rg_scene::hit`), lays out an empty field being edited with room for the caret, and lays out
  hints for empty fields ("Your name", "Company") on the editor's page only; exports never
  contain them.
- The page editor (`features/page_editing/`) keeps a local `TextEditingValue`, sends the latest
  text to the core one call at a time and reads caret and selection back for exactly that text,
  so no keystroke is lost and a typing burst is one undo step.
- Structural keys come from one keymap: Return adds or splits a bullet, Backspace on an empty
  bullet removes it, ⌥↑/⌥↓ move, Tab visits the fields in reading order, Shift+Return is a line
  break where one is allowed.
- Block outlines, handles, toolbars and pickers (`features/page_controls/`) use rectangles the
  core computes from the laid-out runs; Dart never guesses structure from text.

## Persistence

- One JSON file per resume in the data folder, plus `assets/`, `history/`, `trash/`,
  `imports/`, `index.json` and `library.json`. Settings live in a hidden `.settings.json` in the
  application support folder ("Resume Generator"); debug builds use `.devdata/` in the checkout.
- Every file carries a schema version; migrations are pure functions on the JSON value.
- Autosave writes within a second, atomically (temporary file, fsync, rename). A save names the
  revision it is based on; when the file changed on disk the user picks which copy stays and the
  other goes to history.
- History snapshots are gzip-compressed and kept 90 days, the trash 30 days. Backups are ZIP
  files of the data folder in a folder the user chooses.

## Agents (MCP)

- `rg_mcp` implements the tools of [product.md](product.md) with `rmcp`. Tool inputs are Rust
  types with generated schemas, the same types the core validates.
- While the agent server is on, the app listens on `127.0.0.1` on an ephemeral port and writes
  `.agent-server.json` (port and a random token, owner-only permissions) to its support folder.
  A connection must send the token first, then speaks newline-delimited MCP JSON-RPC.
- `resume-generator mcp` is a small stdio bridge that ships next to the app's executable: it
  reads the connection file, connects and copies stdin and stdout. Agent clients run it as their
  MCP command; Settings → Agents shows the exact command.
- Changes from agents are planned on a copy of the document with the editor's own intents. In
  "ask first" mode they wait as a proposal that the user reviews on the page, change by change;
  accepted changes are applied as one undo step with a history snapshot.

## Interface

- State is `flutter_riverpod`; controllers turn user actions into intents. `rg_ui` components take
  values and callbacks and hold no application state.
- Features live in `apps/desktop/lib/features/` (library, editor, page editing, page controls,
  outline, inspector, import, versions, languages, history, settings, onboarding, fill form,
  agents, update, tour); the window shell (title bar, status bar, command palette) in
  `lib/shell/`.
- One list of commands (`appCommands`) feeds the keyboard shortcuts, the command palette and the
  tooltips, so they cannot drift apart. Shortcuts can be changed in Settings; ⌘ maps to Ctrl and
  ⌥ to Alt on Windows and Linux.
- The window has its own title bar: on macOS next to the native traffic lights, on Windows and
  Linux with its own caption buttons.
- The Fill a form window is a second process of the app (`--fill-form <resume id>`), so it can
  float over a browser. It gets the interface language with `--interface-language`.

## Interface languages

The interface is in English, Spanish, Portuguese (Brazil), French, German, Italian, Russian,
Ukrainian, Polish, Turkish, Chinese (Simplified) and Japanese: the language chosen in Settings,
else the system's when it is one of these, else English. This is separate from the languages of
a resume, whose headings, months and "Present" come from `rg_layout`.

- The English text is the key. Dart calls `tr('Paper size')` and
  `trn(count, '{count} version', '{count} versions')` from `rg_ui`; the core calls `tr`, `trf`
  and `trn` from `rg_i18n`. Placeholders are named (`{name}`), and a plural is keyed by its
  English `other` form.
- Catalogs are JSON, one per language: `apps/desktop/assets/i18n/<tag>.json` for the app and
  `core/crates/rg_i18n/catalogs/<tag>.json`, compiled in, for the core (check findings, undo
  labels, import review, Fill a form labels). The app tells the core the language through
  `set_interface_language`.
- Texts are looked up when a widget builds, so a change of language rebuilds the window and
  needs no restart. A text the catalog lacks stays English.
- Texts for agents (MCP tool descriptions, errors and answers) and error messages from the core
  that only describe a failure stay English.

## Distribution

The app is distributed directly and is not sandboxed: the sandbox would block the agent bridge,
the local server, moving the data folder and the Fill a form process.

- Packages are `Resume-Generator-<version>-<platform>.<ext>`: `macos.dmg`, `windows-setup.exe`,
  `windows-portable.zip`, `linux-x86_64.AppImage`. The version is the one in
  `apps/desktop/pubspec.yaml`; a release tag is `v<version>`.
- `tools/package/` builds them (macOS universal, signed and notarized when the secrets exist;
  Windows per-user installer with Inno Setup; Linux AppImage) and puts the MCP bridge next to
  the app's executable.
- CI (`.github/workflows/ci.yml`) runs Rust and Dart checks and the integration tests on all
  three platforms. `release.yml` runs on a `v*` tag, builds the packages, adds `SHA256SUMS` and
  creates a draft GitHub Release.
- Updates: the app reads the latest published GitHub release, downloads the package for its
  platform, verifies it against `SHA256SUMS` and installs it on restart. The decisions are in
  `rg_update`; the network calls are plain `dart:io` requests without user data.
