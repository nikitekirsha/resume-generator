# Testing

Tests describe behavior. A test name states what the code does ("Return in a bullet creates the
next bullet"), not why the test was added.

## The check

Every commit passes, at the root of the repository:

```bash
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

Unit tests sit next to the code, integration tests in `crates/*/tests/`. No test uses the network
or the person's own data folder: tests make their folders in a temporary directory.

## Domain crates

- `rg_model`: every op applies, validates and inverts; an op and its inverse restore the document
  (property tests with `proptest`).
- `rg_layout`: structure and reading-order snapshots in `tests/snapshots` for the sample resume
  in every theme, page size and language (regenerate with `RG_UPDATE_SNAPSHOTS=1`); pagination,
  fit to one page, hit testing.
- `rg_export`: the PDF has the scene's glyph positions and text, `ToUnicode` maps, tags, links
  and metadata; plain text follows reading order. Resumes in Japanese, Chinese, Korean, Arabic
  and Hindi export with fonts installed on the machine (`rg_fonts/tests/system.rs` and
  `rg_export/tests/scripts.rs`; a script no installed font has is skipped with a note), and an
  emoji is named by the layout and refused by the PDF writer.
- `rg_photo`: pictures made in the test: orientation, the centered square, the size cap,
  transparency on white, and refusal of HEIC, other formats, damaged files and pictures beyond
  the limits.
- `rg_import`: fixture files with their expected drafts and doubts.
- `rg_store`: atomic writes, migrations, history retention, conflicts, backups and the
  application's folders, in temporary folders.
- `rg_session`: intents, undo, autosave, views, proposals, the library and exports.
- `rg_mcp`: every tool over JSON-RPC on the real socket, the token handshake, and the stdio
  bridge.
- `rg_update`: versions, a recorded GitHub API response, package choice and checksums.
- `rg_i18n`: plural rules, and the catalogs against the code: every `tr`, `trf` and `trn` call
  has a literal English key, a translation in every language with the same placeholders, and no
  catalog keeps a key the code no longer uses
  (`UPDATE_CATALOGS=1 cargo test -p rg_i18n --test catalogs` adds new keys with empty values and
  drops unused ones).

## Interface

- `rg_page`: caret, selection and word moves; `tests/paint_matches_raster.rs` paints every
  built-in theme, and pages with Japanese, Chinese, Korean and Hindi text set in installed fonts,
  in an offscreen window and compares them with `rg_raster`'s picture of the same page, so the
  glyphs the window draws are the ones the PDF has (macOS and Linux).
- `rg_app/tests/behavior.rs`: the window as a person uses it, with GPUI's `TestAppContext` on a
  temporary data folder: the onboarding, the library's cards and keys, editing on the page,
  pickers, block controls, the photo chosen, dropped and clicked on the page, hover surfaces
  that stay open on the way to them, every dialog and overlay reachable and closed with Esc,
  commands reaching their handlers, changed shortcuts,
  an agent that connects to the real server and proposes changes (`tests/agent`), and an update
  from a recorded release (`tests/release`).
- `rg_app/tests/interface_language.rs`: changing the interface language while the window is
  open. It runs on its own because the language belongs to the whole process.

## Screens

```bash
cargo test -p rg_app --test screens -- --ignored
```

draws every screen, dialog, menu and window the app has into `target/screens/*.png` with GPUI's
real offscreen renderer, at the main window's size, on a new library with the example resumes.
Look at them after a change to the interface. Without `--ignored` the test does nothing, so the
check stays fast.

## Fixtures

`fixtures/alex-morgan.json` is the sample resume most crates test with. It is generated from
`rg_model::fixtures`; `RG_UPDATE_FIXTURES=1 cargo test -p rg_model fixture_file` writes it again.
The example resumes of a new library are in `crates/rg_session/example_resumes/`.

## ATS check

`tools/ats-check` reads PDFs with pdftotext, pdfminer.six, pdfplumber, PyMuPDF and pypdf and
checks that name, contacts, headings, entries and dates come out clean and in order. It needs
poppler (`brew install poppler`) and creates its own Python environment on first use, from
`python3` on the PATH or the Python that `ATS_CHECK_PYTHON` names.

- Any PDF: `tools/ats-check/run.sh file.pdf` with `file.json` (the expected content) beside it.
- Every built-in theme, in English and German and in English with a photo:
  `cargo test -p rg_export --test themes_ats -- --ignored --nocapture`.
