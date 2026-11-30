# Resume Generator desktop app

The application: Flutter interface over the Rust core (`core/crates/rg_bridge`). Architecture:
[docs/architecture.md](../../docs/architecture.md).

## Bridge bindings

The Dart and Rust glue of `rg_bridge` is generated and committed (`lib/src/bridge/`,
`core/crates/rg_bridge/src/frb_generated.rs`). After changing anything under
`core/crates/rg_bridge/src/api/` run, in this folder:

```
flutter_rust_bridge_codegen generate
```

(`flutter_rust_bridge_codegen` 2.13.0, the version of the `flutter_rust_bridge` crate and package; the
configuration is `flutter_rust_bridge.yaml`.)

## Running

`flutter run -d macos` builds the Rust crate through `rust_builder/` (cargokit), which points at
`core/crates/rg_bridge`. Debug builds turn on the crate's `sample` feature
(`core/crates/rg_bridge/cargokit.yaml`), keep their data in `<repo>/.devdata/` and create
the sample resume in an empty library. Release builds use the platform's application-support
folder ("Resume Generator").

## Window

The window opens at 1440 × 900 (the design frame) and cannot be made smaller than 1120 × 720.
On macOS the title bar is hidden and the native traffic lights stay; the application draws its
own title bar to their right. On Windows and Linux the window is frameless and the same bar ends
in caption buttons (not run yet).

## Tests

- `flutter test`: widget and controller tests with a fake core, no native library.
- `flutter test integration_test -d macos`: launches the real app on the real core.
