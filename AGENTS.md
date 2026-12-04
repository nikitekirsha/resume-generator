# AGENTS.md

Rules for everyone who changes this repository, people and coding agents alike.

## Project

Resume Generator: a desktop application (macOS, Windows, Linux) for writing a resume, keeping
versions per job and language, and exporting PDF. Flutter interface, Rust core.

- Product behavior: [docs/product.md](docs/product.md)
- Architecture: [docs/architecture.md](docs/architecture.md)
- Core model: [docs/core-model.md](docs/core-model.md)
- Design system: [docs/design-system.md](docs/design-system.md)
- Testing: [docs/testing.md](docs/testing.md)
- Roadmap: [docs/roadmap.md](docs/roadmap.md)
- Decisions: [docs/decisions/](docs/decisions/)

## Layout

```
core/               Cargo workspace, crates/rg_*
packages/rg_ui/     design system (tokens, icons, components)
packages/rg_page/   page painting and on-page editing primitives
apps/gallery/       component gallery
apps/desktop/       the application
design/             local design export, not versioned (see docs/design-system.md)
```

## Sources of truth

- Behavior: `docs/product.md`.
- Visuals: the design file, through the local export in `design/`. Take sizes, colors, spacing,
  radii and text styles from `design/specs/**.json` and compare the result with
  `design/reference/**.png`. Do not estimate values from images when a spec exists.
- Tokens: `design/tokens/variables.json`. Components use semantic tokens only.
- Nothing from `design/` is committed. Code generated from it is committed as source.

## Code quality

- Follow the layering in `docs/architecture.md`. Domain logic belongs to the Rust core; Flutter
  code presents state and sends ops. `rg_ui` knows nothing about resumes.
- Small units with one responsibility. Names describe what a thing is or does. No abbreviations
  except established ones (`id`, `url`, `pdf`).
- Public APIs are documented with one or two sentences of what and why. Comments explain
  intent or constraints, not what the next line does.
- No dead code, commented-out code, TODOs without an issue, or speculative abstractions.
- Errors are values: Rust uses `Result` with typed errors (`thiserror`); no `unwrap`/`expect` outside
  tests and proven invariants. Dart surfaces failures as state, not as uncaught exceptions.
- No new dependency without a reason in the change description. Prefer well-maintained crates and
  packages listed in the architecture document.
- Formatting and lints are part of the build:
  - Rust (the toolchain of `core/rust-toolchain.toml`): `cargo fmt`,
    `cargo clippy --workspace --all-targets -- -D warnings`
  - Dart (the Dart of the Flutter SDK, not a separately installed one; its formatter decides):
    `dart format .`, `flutter analyze` (no warnings, no infos)

## Dart conventions

- Widgets in `rg_ui` are prefixed `Rg` and are built on the Flutter widgets library, not on Material
  visuals. Interaction states (hover, pressed, focus, disabled) come from input; only semantic
  variants are constructor parameters.
- Every interactive component is reachable and operable with the keyboard and exposes semantics.
- Colors, sizes and text styles come from `RgColors`, `RgSpacing`, `RgRadii`, `RgTextStyles`,
  `RgShadows`. No literal colors or magic numbers in components; a value that exists only in one
  component is a named constant in that component's file.
- One public widget per file, file named after it in snake_case.

## Rust conventions

- Edition 2024, workspace dependencies in `core/Cargo.toml`.
- Crates follow the boundaries in the architecture document; `rg_bridge` only converts types and
  forwards calls.
- Data that crosses the bridge or is stored on disk is versioned and covered by tests.

## Tests

Tests specify behavior and are written with the code they cover. A test name states the behavior
("Backspace on an empty bullet removes it"). Changes to behavior update the tests that describe it;
defect fixes do not add tests named after the defect. Details in `docs/testing.md`.

## Commits

- One logical change per commit, message in the imperative mood ("Add RgButton").
- The tree builds and all tests and lints pass at every commit.

## References

- Flutter: https://docs.flutter.dev
- flutter_rust_bridge: https://cjycode.com/flutter_rust_bridge/
- parley: https://docs.rs/parley · skrifa: https://docs.rs/skrifa · krilla: https://docs.rs/krilla
- rmcp (MCP Rust SDK): https://docs.rs/rmcp · MCP specification: https://modelcontextprotocol.io
- phonenumber: https://docs.rs/phonenumber
- PDF/UA (ISO 14289) for tagged PDF output
- Fonts: Inter (https://rsms.me/inter), JetBrains Mono (https://www.jetbrains.com/lp/mono/),
  Arimo, Cousine, Gelasio, PT Sans, PT Serif (Google Fonts, SIL OFL / Apache 2.0)
