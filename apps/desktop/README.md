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
in caption buttons (the integration tests run it on both in CI).

## Packages

Scripts in `tools/package/` build the release and the package of the platform they run on into
`build/packages/` (set `PACKAGE_OUTPUT` for another folder). Each one also builds the stdio bridge
(`resume-generator`, crate `rg_mcp`) and puts it next to the app's executable, so Settings →
Agents shows a working command. Set `UPDATE_FEED=<owner>/<repository>` to build with update checks
(`--dart-define=UPDATE_FEED=...`); without it the app shows its version only.

| Platform | Command | Result | Needs |
|---|---|---|---|
| macOS | `tools/package/macos.sh` | `Resume-Generator-<version>-macos.dmg`, universal | Xcode, Rust (the script adds the two Apple targets) |
| Windows | `tools/package/windows.ps1` | `…-windows-setup.exe` (per user) and `…-windows-portable.zip` | Visual Studio C++ tools, Inno Setup 6 |
| Linux | `tools/package/linux.sh` | `…-linux-x86_64.AppImage` | Flutter's Linux packages, `appimagetool` |

Without certificates the packages are unsigned (macOS: signed ad hoc). Signing switches on by
itself when its settings exist; CI reads them from repository secrets:

- macOS: `APPLE_SIGNING_IDENTITY` ("Developer ID Application: Name (TEAMID)") signs the bridge,
  the frameworks and the app with the hardened runtime. `APPLE_NOTARY_PROFILE` (a profile made with
  `xcrun notarytool store-credentials`) also notarizes and staples. In CI set the secrets
  `APPLE_CERTIFICATE` (base64 of the `.p12`), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`,
  `APPLE_ID`, `APPLE_TEAM_ID` and `APPLE_APP_PASSWORD` (an app-specific password).
- Windows: `WINDOWS_CERTIFICATE` (base64 of a code-signing `.pfx`) and
  `WINDOWS_CERTIFICATE_PASSWORD` sign the executables and the installer with `signtool`.
- Linux: the AppImage is not signed.

A release is a tag `v<version>` (the version in `pubspec.yaml`): the release workflow builds the
packages with `UPDATE_FEED` set to this repository, adds `SHA256SUMS` and creates a draft
GitHub Release, which a person publishes. The update check reads the latest published release, so
the repository's releases must be public for it to see them.

## Icons

The application icon comes from the design export (`design/app-icon/app-icon-1024.png`, local
and not committed). `python3 tools/icons/generate.py` (Pillow) rewrites the committed icons:
`macos/Runner/Assets.xcassets/AppIcon.appiconset`, `windows/runner/resources/app_icon.ico`
and `linux/icons/` (used by the AppImage), and the gallery's macOS and Windows icons.

## Tests

- `flutter test`: widget and controller tests with a fake core, no native library.
- `flutter test integration_test -d macos` (or `windows`, `linux`): launches the real app on the
  real core. On Linux run it under `xvfb-run` with a window manager (`openbox`) when there is no
  display. Which tests run where: [docs/testing.md](../../docs/testing.md).
