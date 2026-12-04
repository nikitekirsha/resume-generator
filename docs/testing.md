# Testing

Tests describe behavior. A test name states what the code does ("Return in a bullet creates the
next bullet"), not why the test was added. Fixes to existing behavior update or extend the tests
that describe that behavior; they do not add tests named after a defect.

## Rust

- Unit tests next to the code (`#[cfg(test)]`), integration tests in `crates/*/tests/`.
- `rg_model`: every op applies, validates and inverts; applying an op and its inverse restores the
  document (property tests with `proptest`).
- `rg_layout`: structure and reading-order snapshots (plain text files under `tests/snapshots`,
  regenerate with `RG_UPDATE_SNAPSHOTS=1`) for the fixture × built-in themes × page sizes ×
  languages; pagination, "fit to one page" bounds, hit testing; renders compared with the design
  (`cargo test -p rg_layout --test visual -- --ignored`).
- `rg_export`: the PDF written for a scene contains the same glyph positions and text as the
  scene; links and tags are present; plain text follows reading order. Extraction by external
  tools: see "ATS check" below.
- `rg_import`: fixture files with expected drafts and doubts (snapshots).
- `rg_store`: atomic writes, migrations, history retention, conflict detection, using a temporary
  directory.
- `rg_mcp`: every tool through MCP JSON-RPC over the real socket against a temporary workspace
  (results, errors, read-only refusals, an invalid change rejected with its index); the transport
  (wrong or missing token closes the connection, the connection file is 0600 and removed on stop,
  loopback only); the `resume-generator mcp` bridge as a child process (`initialize` and
  `tools/list` through it, and the one-line error when no server runs). Proposals, review,
  staleness, the preview page and open versus closed resumes are tested in `rg_session`.
- `rg_bridge`: the type conversions and the calls it forwards (library, page JSON, outline,
  glyph outlines, intents, undo, autosave) against a temporary data folder; the generated
  `frb_generated.rs` is not tested.

Run: `cargo test --workspace` in `core/`. Lints: `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`.

### ATS check

`tools/ats-check` reads PDFs with pdftotext, pdfminer.six, pdfplumber, PyMuPDF and pypdf and
checks what a screening system would receive (see "Export" in the architecture document). It
needs poppler (`pdftotext`, `pdffonts`; on macOS `brew install poppler`) and creates its own
Python virtual environment in `tools/ats-check/.venv` from the system Python on first use
(`ATS_CHECK_PYTHON` overrides the interpreter; dependencies are pinned in `requirements.txt`).

- Any PDF: `tools/ats-check/run.sh file.pdf` with `file.json` beside it (name, email, phone,
  LinkedIn, headings, entries with dates, reading order). Prints a table per PDF and the
  extracted text of every failure; exits non-zero on any failure.
- The `rg_export` fixtures: `cargo test -p rg_export --test ats_check -- --ignored --nocapture`
  in `core/`. It writes the variants to `core/target/ats/` and requires the plain, contacts,
  letter-spaced (0.08 em, the design's maximum), dark-header and timeline variants and the
  combination of all of them to pass.
- Every built-in theme: `cargo test -p rg_export --test themes_ats -- --ignored --nocapture`
  lays out the sample resume in English and German in each theme, writes the PDFs to
  `core/target/ats/themes/` and checks them with the expectations read from the layout's
  structure.

## Dart

- `packages/rg_ui`: widget tests for every component (states, callbacks, keyboard and focus) and
  golden tests for every variant in the design's UI Kit. Goldens use the bundled Inter and
  JetBrains Mono fonts, loaded in `flutter_test_config.dart`.
- `packages/rg_page`: scene parsing (including errors for malformed JSON), parity of the painter
  with `rg_raster` for every built-in theme (mean absolute RGB difference and the share of pixels
  differing by more than 64, calibrated for anti-aliasing differences between Skia and
  tiny-skia), goldens of `RgPageView`, dashed-line pixel checks. They run without the native
  library. The fixtures in `packages/rg_page/test/fixtures` come from
  `cargo run -p rg_devtools --bin scene-fixtures -- ../packages/rg_page/test/fixtures` (in
  `core/`); regenerate them when layout, themes or fonts change, then update the goldens.
- `apps/desktop`: widget and controller tests (`flutter test`) run against a fake `ResumeCore`
  (the interface the providers depend on), so they need no native library; integration tests
  (`flutter test integration_test -d macos`) launch the real app on the real core with a
  temporary data folder and check the page is drawn (glyph pixels), the status bar and an edit
  that is saved, the inspector, the outline and Export PDF on the real core, and an agent that
  connects to the local socket with the token of the connection file, proposes changes over
  JSON-RPC and has them reviewed, accepted and undone. Widget tests cover
  every region of the window (title bar, outline, inspector tabs, canvas, status bar); two goldens
  show the whole window at 1440 × 900 (Design and Check tabs) over the recorded page of
  `packages/rg_page/test/fixtures`. After changing `core/crates/rg_bridge/src/api/` regenerate the bindings
  (`apps/desktop/README.md`).
  Integration tests drive a real window: the Flutter engine syncs modifier keys with the
  physical keyboard, so do not type on the machine while they run, and make sure no earlier
  test app is still running. They assert behavior only; timings are printed, not asserted.

Run: `flutter test` in each package. Lints: `flutter analyze`, `dart format --set-exit-if-changed .`.

Golden files are regenerated only for intended visual changes: `flutter test --update-goldens`.
