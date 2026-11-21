# Testing

Tests describe behavior. A test name states what the code does ("Return in a bullet creates the
next bullet"), not why the test was added. Fixes to existing behavior update or extend the tests
that describe that behavior; they do not add tests named after a defect.

## Rust

- Unit tests next to the code (`#[cfg(test)]`), integration tests in `crates/*/tests/`.
- `rg_model`: every op applies, validates and inverts; applying an op and its inverse restores the
  document (property tests with `proptest`).
- `rg_layout`: scene snapshots (`insta`) for fixture resumes × built-in themes × page sizes;
  pagination and "fit to one page" bounds.
- `rg_export`: the PDF written for a scene contains the same glyph positions and text as the
  scene; links and tags are present; plain text follows reading order.
- `rg_import`: fixture files with expected drafts and doubts (snapshots).
- `rg_store`: atomic writes, migrations, history retention, conflict detection, using a temporary
  directory.

Run: `cargo test --workspace` in `core/`. Lints: `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`.

## Dart

- `packages/rg_ui`: widget tests for every component (states, callbacks, keyboard and focus) and
  golden tests for every variant in the design's UI Kit. Goldens use the bundled Inter and
  JetBrains Mono fonts, loaded in `flutter_test_config.dart`.
- `packages/rg_page`: painter goldens from recorded scene fixtures (JSON), hit-testing and caret
  geometry from fixture hit maps. These run without the native library.
- `apps/desktop`: widget tests for screens with fake providers; integration tests
  (`integration_test`) for main flows against the real core.

Run: `flutter test` in each package. Lints: `flutter analyze`, `dart format --set-exit-if-changed .`.

Golden files are regenerated only for intended visual changes: `flutter test --update-goldens`.
