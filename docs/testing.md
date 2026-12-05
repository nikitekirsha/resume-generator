# Testing

Tests describe behavior. A test name states what the code does ("Return in a bullet creates the
next bullet"), not why the test was added.

## Rust

`cargo test --workspace` in `core/`. Unit tests sit next to the code, integration tests in
`crates/*/tests/`.

- `rg_model`: every op applies, validates and inverts; an op and its inverse restore the document
  (property tests with `proptest`).
- `rg_layout`: structure and reading-order snapshots in `tests/snapshots` for the sample resume
  in every theme, page size and language (regenerate with `RG_UPDATE_SNAPSHOTS=1`); pagination,
  fit to one page, hit testing.
- `rg_export`: the PDF has the scene's glyph positions and text, `ToUnicode` maps, tags, links
  and metadata; plain text follows reading order.
- `rg_import`: fixture files with their expected drafts and doubts.
- `rg_store`: atomic writes, migrations, history retention, conflicts, in temporary folders.
- `rg_mcp`: every tool over JSON-RPC on the real socket, the token handshake, and the
  `resume-generator mcp` bridge as a child process.
- `rg_update`: versions, a recorded GitHub API response, package choice and checksums. No network.
- `rg_i18n`: plural rules, and the catalogs against the code: every `tr`, `trf` and `trn` call
  has a literal English key and a translation in every language
  (`UPDATE_CATALOGS=1 cargo test -p rg_i18n --test catalogs` adds new keys with empty values and
  drops unused ones).

### ATS check

`tools/ats-check` reads PDFs with pdftotext, pdfminer.six, pdfplumber, PyMuPDF and pypdf and
checks that name, contacts, headings, entries and dates come out clean and in order. It needs
poppler (`brew install poppler`) and creates its own Python environment on first use.

- Any PDF: `tools/ats-check/run.sh file.pdf` with `file.json` (the expected content) beside it.
- Every built-in theme:
  `cargo test -p rg_export --test themes_ats -- --ignored --nocapture` in `core/`.

## Dart

`flutter test` in `packages/rg_ui`, `packages/rg_page` and `apps/desktop`.

- `rg_ui`: every component's states, callbacks, keyboard and semantics.
- `rg_page`: scene parsing and painting. The scene fixtures in `test/fixtures` come from
  `cargo run -p rg_devtools --bin scene-fixtures -- ../packages/rg_page/test/fixtures` in `core/`;
  regenerate them when layout, themes or fonts change.
- `apps/desktop`: widget and controller tests against a fake `ResumeCore`, without the native
  library.
- `test/interface_catalogs_test.dart` does for the app what the `rg_i18n` catalog test does for
  the core, over `lib` and both packages (`UPDATE_CATALOGS=1` the same way). Tests run in
  English.
- Integration tests (`flutter test integration_test -d macos`, or `windows`, `linux`) launch the
  real app on the real core with a temporary data folder: the page is drawn, edits are saved, PDF
  export works, and an agent connects, proposes changes and has them reviewed. They drive a real
  window, so don't type while they run.
