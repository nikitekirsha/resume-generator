# AGENTS.md

Rules for this repository.

- [Product behavior](docs/product.md)
- [Architecture](docs/architecture.md)
- [Core model](docs/core-model.md)
- [Testing](docs/testing.md)
- Building and packaging: [apps/desktop/README.md](apps/desktop/README.md)

## Layout

```
core/               Cargo workspace, crates/rg_*
packages/rg_ui/     interface components, tokens and icons
packages/rg_page/   page painting and on-page editing primitives
apps/desktop/       the application
tools/              packaging, icons, ATS check
```

## Code

- Domain logic belongs to the Rust core; Flutter code presents state and sends ops. `rg_ui` knows
  nothing about resumes. `rg_bridge` only converts types and forwards calls.
- Small units with one responsibility, names that say what a thing is or does.
- Public APIs get a one or two sentence doc comment. Comments explain intent, not the next line.
- Errors are values: `Result` with `thiserror` types in Rust, no `unwrap`/`expect` outside tests.
  Dart shows failures as state.
- Data that crosses the bridge or is stored on disk is versioned and covered by tests.
- New dependencies need a reason in the change description.

### Dart

- `rg_ui` widgets are prefixed `Rg` and built on the widgets library, not Material. Hover, pressed,
  focus and disabled come from input; only semantic variants are constructor parameters.
- Every interactive component works with the keyboard and exposes semantics.
- Colors, sizes and text styles come from `RgColors`, `RgSpacing`, `RgRadii`, `RgTextStyles`,
  `RgShadows`. A value used by one component only is a named constant in its file.
- One public widget per file, named after it in snake_case.

### Rust

- Edition 2024, workspace dependencies in `core/Cargo.toml`, toolchain in
  `core/rust-toolchain.toml`.

## Checks

Every commit builds and passes:

```bash
cd core && cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

```bash
dart format --set-exit-if-changed $(git ls-files '*.dart' | grep -v /cargokit/)
```

Then `flutter analyze` and `flutter test` in `packages/rg_ui`, `packages/rg_page` and
`apps/desktop`. Use the Dart that comes with Flutter; the vendored `cargokit` keeps its own
formatting.

## Tests

A test name states the behavior ("Backspace on an empty bullet removes it"). A change to behavior
updates the tests that describe it; a fix does not add a test named after the bug.
