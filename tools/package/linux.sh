#!/bin/bash
# Builds the Linux release and packs it as
# target/package/Resume-Generator-<version>-linux-x86_64.AppImage.
#
# The one binary, `resume-generator` (the application, and the stdio bridge as
# `resume-generator mcp`), goes into AppDir/usr/bin; AppRun starts it with the AppImage's
# arguments.
#
# Needs a Rust toolchain, a C compiler, the libraries GPUI links against (Debian and Ubuntu:
# pkg-config libfontconfig-dev libxcb1-dev libxkbcommon-x11-dev; Wayland and Vulkan are loaded
# when the app starts), and `appimagetool` (the AppImage of
# https://github.com/AppImage/appimagetool) on PATH or named by APPIMAGETOOL.
# Environment:
#   UPDATE_FEED     owner/repository whose releases are the updates (default: this
#                 repository); empty turns update checks off.
#   PACKAGE_OUTPUT  where the AppImage goes (default target/package).
#   APPIMAGETOOL    the appimagetool program.
set -euo pipefail
# shellcheck source=tools/package/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

version="$(app_version)"
here="$repository_root/tools/package/linux"
appdir="$repository_root/target/package-linux/AppDir"
image="$output_folder/Resume-Generator-$version-linux-x86_64.AppImage"
binary="$repository_root/target/release/resume-generator"

echo "==> Application"
build_release
check_bridge_error_line "$binary"

echo "==> AppDir"
rm -rf "$appdir"
mkdir -p "$appdir/usr/bin" "$output_folder"
install -m 755 "$binary" "$appdir/usr/bin/resume-generator"
install -m 755 "$here/AppRun" "$appdir/AppRun"
cp "$here/resume-generator.desktop" "$appdir/"
cp "$icons/linux/resume-generator-512.png" "$appdir/resume-generator.png"
for size in 128 256 512; do
  mkdir -p "$appdir/usr/share/icons/hicolor/${size}x${size}/apps"
  cp "$icons/linux/resume-generator-$size.png" \
    "$appdir/usr/share/icons/hicolor/${size}x${size}/apps/resume-generator.png"
done
ln -sf resume-generator.png "$appdir/.DirIcon"

echo "==> AppImage"
rm -f "$image"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "${APPIMAGETOOL:-appimagetool}" --no-appstream "$appdir" "$image"
chmod +x "$image"
echo "Wrote $image"
