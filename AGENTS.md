# AGENTS.md

Rules for this repository.

- [Product behavior](docs/product.md)
- [Architecture](docs/architecture.md)
- [Core model](docs/core-model.md)
- [Testing](docs/testing.md)

## Layout

```
Cargo.toml          the workspace
crates/rg_*         the domain crates, the interface crates and the application
fixtures/           sample data shared by tests
tools/              packaging, icons, ATS check
```

## Code

- Domain logic belongs to the domain crates; the interface presents state and sends intents.
  Interface components know nothing about resumes.
- Small units with one responsibility, names that say what a thing is or does.
- Public APIs get a one or two sentence doc comment. Comments explain intent, not the next line.
- Errors are values: `Result` with `thiserror` types, no `unwrap`/`expect` outside tests. The
  interface shows failures as state.
- Data stored on disk is versioned and covered by tests.
- New dependencies need a reason in the change description.
- Edition 2024, workspace dependencies in `Cargo.toml`, toolchain in `rust-toolchain.toml`.

## Checks

Every commit builds and passes:

```bash
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

## Tests

A test name states the behavior ("Backspace on an empty bullet removes it"). A change to behavior
updates the tests that describe it; a fix does not add a test named after the bug.
