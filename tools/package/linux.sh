#!/bin/bash
# Builds the Linux release and packs it as
# build/packages/Resume-Generator-<version>-linux-x86_64.AppImage.
#
# The Flutter bundle and the stdio bridge (`resume-generator`, crate rg_mcp) go side by side into
# AppDir/usr/bin; AppRun starts the application, or the bridge for `mcp`.
#
# Needs the packages Flutter's Linux desktop build needs (clang, cmake, ninja, pkg-config,
# libgtk-3-dev, libstdc++-12-dev), a Rust toolchain, and `appimagetool` (the AppImage of
# https://github.com/AppImage/appimagetool) on PATH or named by APPIMAGETOOL.
# Environment:
#   UPDATE_FEED     owner/repository: turns update checks on in this build.
#   PACKAGE_OUTPUT  where the AppImage goes (default build/packages).
#   APPIMAGETOOL    the appimagetool program.
set -euo pipefail
# shellcheck source=tools/package/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

version="$(app_version)"
here="$repository_root/tools/package/linux"
bundle="$desktop_app/build/linux/x64/release/bundle"
appdir="$repository_root/build/package-linux/AppDir"
image="$output_folder/Resume-Generator-$version-linux-x86_64.AppImage"

echo "==> Bridge"
(cd "$repository_root/core" && cargo build --release --locked -p rg_mcp --bin resume-generator)

echo "==> Application"
# shellcheck disable=SC2046
(cd "$desktop_app" && flutter build linux --release $(update_feed_define))
cp "$repository_root/core/target/release/resume-generator" "$bundle/resume-generator"
check_bridge_error_line "$bundle/resume-generator"

echo "==> AppDir"
rm -rf "$appdir"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/icons/hicolor/512x512/apps" "$output_folder"
cp -R "$bundle/." "$appdir/usr/bin/"
install -m 755 "$here/AppRun" "$appdir/AppRun"
cp "$here/app.resumegenerator.resume_generator.desktop" "$appdir/"
cp "$desktop_app/linux/icons/resume-generator-512.png" "$appdir/resume-generator.png"
cp "$desktop_app/linux/icons/resume-generator-512.png" \
  "$appdir/usr/share/icons/hicolor/512x512/apps/resume-generator.png"
ln -sf resume-generator.png "$appdir/.DirIcon"

echo "==> AppImage"
rm -f "$image"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "${APPIMAGETOOL:-appimagetool}" --no-appstream "$appdir" "$image"
chmod +x "$image"
echo "Wrote $image"
