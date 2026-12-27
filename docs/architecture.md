# Architecture

## Overview

One Rust workspace builds one binary, `resume-generator`: the desktop application, and with
`mcp` the stdio bridge agents start.

- **Domain crates** own resumes: the document model and its operations, undo, persistence,
  history, page layout, PDF and text export, import, the screening check, the agent server and
  updates. They know nothing about windows and are tested on their own.
- **Interface crates** own presentation and input on GPUI with GPUI Kit (`gpui-kit`): windows,
  screens, keyboard, the input method, and painting the page the core lays out.

The resume page must look the same on screen and in the PDF, line and page breaks included. One
layout engine produces a display list (the scene); the window paints it with GPUI and `krilla`
writes it to PDF, both with the same font files, glyph ids and positions.

```
┌──────────────────────────────── interface ────────────────────────────┐
│ rg_app     the binary: windows, screens, commands, keys, menus         │
│ rg_page    page painting, caret and selection marks, text editing keys │
│ rg_ui      kit setup: the theme, sizes, layout helpers                 │
└───────────────▲───────────────────────────────────┬───────────────────┘
                │ views, scenes, hit maps           │ intents, undo, autosave tick
┌───────────────┴───────────────── domain ──────────▼───────────────────┐
│ rg_session library, open resume, intents, undo, autosave, views, export│
│ rg_model   schema, ids, localized text, versions, ops, validation, undo│
│ rg_store   files, history snapshots, trash, backups, app folders       │
│ rg_theme   resume theme tokens and layout switches                     │
│ rg_fonts   fonts: registry, matching, system fallback, outlines        │
│ rg_layout  text shaping, line breaking, pagination → Scene + HitMap    │
│ rg_scene   laid-out pages, structure tree, hit testing, picture map    │
│ rg_photo   picture → the stored square JPEG of the photo               │
│ rg_raster  page to image for library thumbnails                        │
│ rg_export  Scene → PDF (krilla); plain text; ZIP; JSON                 │
│ rg_check   screening score, hints, keyword match                       │
│ rg_import  PDF / DOCX / text / JSON → draft + doubts                   │
│ rg_mcp     MCP tools, local server, the `mcp` stdio bridge             │
│ rg_update  release feed, package choice, checksums                     │
│ rg_i18n    interface texts in the chosen language                      │
└───────────────────────────────────────────────────────────────────────┘
```

Dependencies point one way: `rg_app → rg_page → rg_ui`, and the interface crates depend on the
domain, never the reverse. `rg_ui` and `rg_page` know nothing about resumes beyond the scene.

## Page pipeline

1. **Resolve.** `rg_model` turns (document, version, language) into a `ResolvedResume`: included
   sections and entries in order, version overrides applied, every text tagged with the field it
   comes from and whether its translation is missing.
2. **Lay out.** `rg_layout` shapes text with `parley` over the bundled fonts, and the installed
   fonts `rg_fonts` finds for characters they lack, and paginates:
   a heading never ends a page, an entry's head stays with its first line, a paragraph keeps two
   lines on each side of a break. "Fit to one page" searches the spacing and font scale within
   the theme's bounds. The result is an `rg_scene::Document`: per page a display list (text runs
   with glyph ids at absolute positions and the source range they show, rectangles, lines,
   ellipses, links, images) and a structure tree (sections, headings, paragraphs, lists,
   figures) in reading order. Every change lays out the whole resume again, in well under a
   millisecond in release.
   An image item names its picture by a key; the bytes travel beside the document in an
   `rg_scene::Images` map (the photo's JPEG under its file name), which the session reads once
   per photo file and hands to the painter, the PDF writer and the rasterizer. The session lays
   out a photo only when its file is there and is a readable JPEG; otherwise the page is the one
   without a photo.
3. **Paint.** `rg_page` paints a scene page with GPUI's own primitives: glyphs with
   `paint_glyph` from the bundled font files, registered with the text system at start (a check
   that each face resolves to its own file guards that glyph ids match); rectangles as quads;
   rules and ellipses as paths; pictures with `paint_image` and rounded corners, decoded the
   first time a page shows them and kept by key. GPUI caches the glyphs, so a page is sharp at every zoom. A font
   found on the system is looked up in the text system by its family, weight and slant when a
   page first shows it and passes the same check; if the text system resolves another face, its
   glyphs are filled from their outlines instead.
4. **Export.** `rg_export` writes the same scene with `krilla`: identical glyphs and positions,
   embedded font subsets, `ToUnicode` maps from the source ranges, link annotations, pictures
   embedded as the JPEG files they are and clipped to their rounded shape, and tagged PDF from the
   structure tree (PDF/UA-1 when structured data is on; a figure carries the image item's
   alternative text, the person's name). Plain text walks the structure tree and skips figures.
   `rg_raster` paints the same items with `tiny-skia` for thumbnails and agents' page pictures.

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
radii) and layout switches (heading style, header layout, the arrangement of the contacts and
how their links print, entry style, bullet glyph, the color and gap of each part of an
entry, separators), and what kinds of sections do differently from the rest (`sections`, by the
kind's name), which layout lays over the theme for the sections of that kind. A switch or
token added later is optional in a theme file and left out while it has its default, so a
file that does not use it reads in an older version of the application. Layout has no
constants of its own. The built-in themes are JSON files in
`rg_theme/themes/`, embedded at build time. A version can adjust its theme (Customize panel,
accent, density, font); the result is stored in the version as a versioned custom theme file,
which can also be saved and imported.

Resume fonts are bundled and embedded: Arimo, Gelasio, PT Sans, PT Serif, Cousine and Inter.
`rg_fonts` matches faces, falls back per glyph (serif → PT Serif, sans → Arimo, mono → Cousine)
and serves outlines and metrics.

Characters none of them has are taken from fonts installed on the system. `rg_fonts` lists the
system's fonts with `fontique` the first time a character needs one (a fraction of a second, once
per run), asks the system which family it uses for the character's script in the resume's
language, then tries well-known families (Hiragino Sans, PingFang, Apple SD Gothic Neo, Geeza
Pro, Kohinoor Devanagari; Yu Gothic, Microsoft YaHei, Malgun Gothic, Segoe UI, Nirmala UI; Noto).
A face is used only when the character has an outline in it that the PDF can embed: colour fonts,
outline formats `skrifa` cannot read and fonts whose license forbids embedding are skipped. The
chosen face is copied out of its file into a font of its own and gets the next `FontId` after the
bundled ones, so layout, the page painter, the rasterizer and the PDF all use the same glyphs;
these ids hold for the running process only. Emoji never print: colour glyphs do not go into a
tagged PDF reliably. A character nothing prints keeps the requested font's missing-glyph box; the
layout lists it with the texts that hold it, the check turns that into an error that blocks the
PDF, and the PDF writer refuses such a glyph with an `ExportError::Unprintable` naming the
characters. Control characters never reach a font, which would draw that box for them: the
layout shows a tab, or another one that is white space and no line break, as a space and leaves
the rest and the byte order mark out of the text it shapes, so the page and the PDF read without
them while the stored text is unchanged. Chinese, Japanese, Thai and the other scripts without
spaces break lines with dictionaries compiled into the binary (parley's `complex-scripts`).

The resume's language sets the base direction: in a language written right to left every
paragraph is shaped right to left and set flush right, and the builder mirrors the bullet marker,
the dates column and the heading decorations. Contacts and the items of a row are shaped one by
one in the direction of their own first letter.

## Screening check

`rg_check` reads a resume, version and language and never changes them. Errors block the PDF
(no name, no sections, an invalid email, phone or link); hints lower the score (missing contacts,
bullets without numbers, date problems, untranslated texts, more than one page, and so on). Every
finding names the fields that "Open" jumps to. `match_job` compares a job post with the version
using an embedded vocabulary of terms and aliases; "Fit to the job" returns ops that hide bullets
without a matching keyword, applied as one undo step.

## The photo

`rg_photo` is the one place a picture becomes the photo: it accepts JPEG, PNG and WebP (decoded
with the pure-Rust decoders of `image`), refuses HEIC by its file type, a file over 40 MB and a
picture over 80 megapixels or 20000 pixels a side before decoding, applies the EXIF orientation,
crops the centered square, scales it down to at most 600 pixels, lays transparency on white and
encodes a JPEG at quality 85 without metadata. The file is named `photo-<hash>.jpg` after the
first 8 hex digits of the BLAKE3 hash of those bytes. The session stores it in the asset folder
and points the header at it in the same undo step that shows it in the open version.

The header builder reserves a square of the theme's `photo_size` (with `photo_radius` and
`photo_gap`; theme files without them get 72, 36 and 18 points) at the end of a left-aligned or
block header, mirrored right to left, and above the text of a centered one; the text loses that
width, and the header grows to hold the photo and its padding. The figure is the header's last
structure node, after its text.

## Import

`rg_import` turns a PDF with a text layer, a DOCX, pasted text or a JSON backup into a draft
resume with one version and a list of doubts (ambiguous or swapped dates, entries without dates,
a long skills list with a proposed grouping, lines that fit nowhere). PDFs
are read by an own content stream interpreter over `lopdf`: characters with positions become
rows, words and columns. One document's reading has a budget of glyphs, operations and unpacked
content (64 MB, which also bounds the object streams `lopdf` unpacks while loading); a stream is
unpacked only as far as the budget left, and a document that uses it up is read no further and
its review says the text was cut. DOCX is read with `zip` and `quick-xml`. One text parser handles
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
- The editor implements GPUI's `EntityInputHandler`, so typing, the input method's marked text
  and its candidate window work as in any text field. `rg_page::FieldText` keeps the field's
  text, selection and composition; each change goes to the session as one intent, the page is
  laid out again before the next frame, and the caret and selection are read from that layout.
- Keys: `rg_page::keys` moves the caret and selects; the editor's keymap handles what means
  something for the document: Return adds or splits a bullet, Backspace on an empty bullet
  removes it, ⌥↑/⌥↓ move, Tab visits the fields in reading order, Shift+Return is a line break
  where one is allowed.
- Block outlines, handles, toolbars and pickers use rectangles the core computes from the
  laid-out runs; the interface never guesses structure from text. A hover surface stays open
  while the pointer travels from its block across the gap onto it.

## Persistence

- One JSON file per resume in the data folder, plus `assets/`, `history/`, `trash/`,
  `imports/`, `index.json` and `library.json`. Settings live in a hidden `.settings.json` in the
  application support folder ("Resume Generator"), which is also the default data folder;
  automatic backups go to "Resume Generator Backups" beside it. Debug builds use `.devdata/` in
  the checkout instead and never touch those folders (`rg_store::AppFolders`).
- Every file carries a schema version; migrations are pure functions on the JSON value.
- Autosave writes within a second (a GPUI timer asks the session whether a save is due), atomically (temporary file, fsync, rename). A save names the
  revision it is based on. When the file changed on disk, saving stops and the status bar says
  "Changed in another window"; its button asks which copy stays (the session's
  `resolve_keep_mine` or `resolve_take_disk`), and the other goes to history. The shell asks the
  same before the resume closes, another one opens or the app quits.
- History snapshots are gzip-compressed and kept 90 days, the trash 30 days. Pruning the history
  also deletes the photo files that neither a resume nor any snapshot left names. Backups are ZIP
  files of the data folder in a folder the user chooses, named with the local date and time;
  they leave out the trash and `exports/`, whose files can be made again. Restoring a backup
  takes a resume that is also in the trash out of it before replacing it, and trashing a resume
  replaces an older trash entry of it. Trashing and moving the data folder undo a half-done
  step: a failed trash leaves the resume and its assets in place, a failed move removes what it
  copied.
- Backing up, restoring a backup and moving the data folder run on a background thread, one at a
  time (`backups::run`); the Storage buttons show the work as it runs. Restoring and moving close
  the open resume first, once it may close, and open it again after, whatever the outcome.
- The workspace has a write gate (`rg_session::storage::Writes`) shared by every session and the
  agent server. Each change of the library (saving, creating, renaming, trashing, history
  snapshots, agent writes) enters it; a restore or move holds it, waits for the writes under way
  and refuses new ones with `SessionError::LibraryBusy` until it is done. A write that starts
  another on the same thread goes through, so nested steps finish. After a move the old
  workspace stays held, and `Workspace::open_moved` opens the new one with the proposals carried
  over; `open_another` opens a different library without them. The interface reads the same
  state from `backups::holding_library` to disable the library's actions and to make Quit wait.

## Agents (MCP)

- `rg_mcp` implements the tools of [product.md](product.md) with `rmcp`. Tool inputs are Rust
  types with generated schemas, the same types the core validates.
- While the agent server is on (Settings → Agents or the Agent tab), the app runs it on its own
  Tokio runtime over the same workspace the windows use. It listens on `127.0.0.1` on an
  ephemeral port and writes `.agent-server.json` (port and a random token, owner-only
  permissions) to the application support folder. A connection must send the token first, then
  speaks newline-delimited MCP JSON-RPC. Server events reach the windows over a channel.
- `resume-generator mcp` is the stdio bridge: the same binary, without a window. It reads the
  connection file, connects and copies stdin and stdout. Agent clients run it as their MCP
  command; Settings → Agents shows the exact command for this copy of the app.
- Changes from agents are planned on a copy of the document with the editor's own intents. In
  "ask first" mode they wait as a proposal that the user reviews on the page, change by change;
  accepted changes are applied as one undo step with a history snapshot.

## The application

`rg_app` holds the windows and the screens; domain decisions stay in `rg_session` and the crates
below it.

- **State.** `AppData`, a GPUI global, holds the workspace (the data folder), the settings and
  the system's language. The main window's `Shell` shows the onboarding on the first start, then
  the library or one `Editor`, an entity around the resume's `Session`. Screens read views from
  the session and send intents.
- **Library** (`library/`): the sidebar's lists, search, the cards with thumbnails painted on a
  background thread, the card menu and the ways to start. **Import** (`import/`): a file chosen or
  dropped, or pasted text, then the review dialog.
- **Editor** (`editor/`): title bar, outline, the desk with the pages, inspector (Design, Content,
  Check, Agent), status bar, page editing, block controls and pickers, versions, languages,
  history, proposals, the tour.
- **Settings** (`settings/`) is a window of its own with the panes General, Agents, Import &
  export, Storage and Keyboard. **Fill a form** (`fill_form.rs`) is a floating window per resume
  in the same process.
- **Commands.** `commands.rs` is the one list of commands: each has an id, a label, an icon,
  default keys and the context its keys work in. Key bindings, the command palette, the menu bar,
  tooltips and Settings → Keyboard are made from it, so they cannot drift apart. Changed keys are
  stored in the settings and rebound while the app runs (`keymap.rs`). `secondary` is ⌘ on macOS
  and Ctrl elsewhere.
- **Windows.** Every window draws its own title bar: on macOS next to the native traffic lights,
  on Windows and Linux with its own caption buttons. Dialogs, popovers and toasts are GPUI Kit
  components; Esc closes every overlay.
- **Updates** (`updates/`): a check a day and on request, the download with its checksum, and
  installing on restart. The decisions are in `rg_update`; the requests use `ureq` with `rustls`
  on a background thread and carry no user data. A build checks the releases of the repository
  in the workspace manifest, or of `UPDATE_FEED=owner/repository` when it was built with one; an
  empty `UPDATE_FEED` builds without update checks.
- **Unsafe code.** The workspace denies `unsafe_code`.

## Interface languages

The interface is in English, Spanish, Portuguese (Brazil), French, German, Italian, Russian,
Ukrainian, Polish, Turkish, Chinese (Simplified) and Japanese: the language chosen in Settings,
else the system's when it is one of these, else English. This is separate from the languages of
a resume, whose headings, months and "Present" come from `rg_layout`.

- The English text is the key: `tr("Paper size")`, `trf("{name} settings", …)` and
  `trn(count, "{count} version", "{count} versions", …)` from `rg_i18n`. Placeholders are named,
  and a plural is keyed by its English `other` form.
- Catalogs are JSON, one per language, in `crates/rg_i18n/catalogs/<tag>.json`, compiled in.
- Texts are looked up when a view renders, so a change of language redraws the windows and the
  menu bar and needs no restart. A text the catalog lacks stays English.
- Texts for agents (MCP tool descriptions, errors and answers) stay English, and so does the
  `Display` of an error. A failure shown to the person is worded by `SessionError::message`
  (`UpdateError::message` for updates, `DateProblem::message` for typed dates) in the interface
  language, saying what they can do where they can do something; only failures a defect causes
  keep their English description. The activity log tells why an agent's call failed in the
  person's words, or that the request did not fit the resume.
- Texts that name a shortcut take its keys from the keymap in force and write them the way the
  platform does ("⌘Z" on a Mac, "Ctrl+Z" elsewhere). A state kept by hand is stored with its
  reason only; the history words it, with the keys in force, when it shows it.

## Distribution

The app is distributed directly and is not sandboxed: the sandbox would block the agent bridge,
the local server and moving the data folder.

- Packages are `Resume-Generator-<version>-<platform>.<ext>`: `macos.dmg`, `windows-setup.exe`,
  `windows-portable.zip`, `linux-x86_64.AppImage`. The version is the one of the `rg_app`
  crate; a release tag is `v<version>`.
- `tools/package/` builds them into `target/package/`: on macOS an `.app` bundle (ad-hoc signed,
  or signed and notarized when the signing identity and notary profile are set; universal with
  `UNIVERSAL=1`) and a disk image; on Windows a per-user installer with Inno Setup and a ZIP; on
  Linux an AppImage. Each checks that the bridge fails with one clear line when no app runs.
- Updates read the latest published GitHub release over HTTPS only (redirects included), download
  the package for the platform into a hidden `.update` folder of the application's own folder,
  made anew for each download and readable only by the user, stop when more arrives than the
  release lists, verify it against `SHA256SUMS`, hash it again right before installing and
  install it on restart.
