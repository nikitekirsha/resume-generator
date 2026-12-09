#!/bin/bash
# Builds the macOS release as target/package/Resume Generator.app and packs it as
# target/package/Resume-Generator-<version>-macos.dmg.
#
# Steps: `cargo build --release -p rg_app` (one binary, `resume-generator`, which is both the
# application and, as `resume-generator mcp`, the stdio bridge agents start); the bundle with
# tools/package/macos/Info.plist and the icon; signing; a disk image with a link to Applications;
# notarization.
#
# Without a certificate the app is signed ad hoc, which is enough to run it on this Mac, and the
# image is unsigned.
# Environment:
#   UNIVERSAL               1: builds arm64 and x86_64 and joins them into one universal binary;
#                           otherwise the binary is for this Mac only.
#   APPLE_SIGNING_IDENTITY  "Developer ID Application: Name (TEAMID)": signs with the hardened
#                           runtime and a secure timestamp.
#   APPLE_NOTARY_PROFILE    a `notarytool store-credentials` profile name: notarizes the app and
#                           the image and staples the tickets (needs APPLE_SIGNING_IDENTITY).
#   UPDATE_FEED             owner/repository whose releases are the updates (default: this
#                         repository); empty turns update checks off.
#   PACKAGE_OUTPUT          where the app and the image go (default target/package).
set -euo pipefail
# shellcheck source=tools/package/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

version="$(app_version)"
product="Resume Generator"
identity="${APPLE_SIGNING_IDENTITY:--}"
here="$repository_root/tools/package/macos"
work="$repository_root/target/package-macos"
app="$output_folder/$product.app"
image="$output_folder/Resume-Generator-$version-macos.dmg"
# The oldest macOS the app runs on; the Info.plist says the same.
export MACOSX_DEPLOYMENT_TARGET=12.0

sign() {
  if [ "$identity" = "-" ]; then
    codesign --force --options runtime --sign - "$@"
  else
    codesign --force --options runtime --timestamp --sign "$identity" "$@"
  fi
}

echo "==> Application"
rm -rf "$work"
mkdir -p "$work" "$output_folder"
if [ "${UNIVERSAL:-}" = "1" ]; then
  targets=(aarch64-apple-darwin x86_64-apple-darwin)
  binaries=()
  for target in "${targets[@]}"; do
    (cd "$repository_root" && rustup target add "$target" >/dev/null)
    build_release "$target"
    binaries+=("$repository_root/target/$target/release/resume-generator")
  done
  lipo -create -output "$work/resume-generator" "${binaries[@]}"
else
  build_release
  cp "$repository_root/target/release/resume-generator" "$work/resume-generator"
fi
check_bridge_error_line "$work/resume-generator"

echo "==> Bundle"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
sed "s/@VERSION@/$version/g" "$here/Info.plist" >"$app/Contents/Info.plist"
plutil -lint -s "$app/Contents/Info.plist"
printf 'APPL????' >"$app/Contents/PkgInfo"
install -m 755 "$work/resume-generator" "$app/Contents/MacOS/resume-generator"
cp "$icons/macos/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"

echo "==> Signing ($([ "$identity" = "-" ] && echo "ad hoc" || echo "$identity"))"
sign "$app"
codesign --verify --deep --strict "$app"

if [ -n "${APPLE_NOTARY_PROFILE:-}" ]; then
  [ "$identity" != "-" ] || { echo "APPLE_NOTARY_PROFILE needs APPLE_SIGNING_IDENTITY." >&2; exit 1; }
  echo "==> Notarizing the application"
  ditto -c -k --keepParent "$app" "$work/app.zip"
  xcrun notarytool submit "$work/app.zip" --keychain-profile "$APPLE_NOTARY_PROFILE" --wait
  xcrun stapler staple "$app"
fi

echo "==> Disk image"
staging="$work/image"
mkdir -p "$staging"
ditto "$app" "$staging/$product.app"
ln -s /Applications "$staging/Applications"
rm -f "$image"
hdiutil create -volname "$product" -srcfolder "$staging" -fs HFS+ -format UDZO -ov "$image" >/dev/null
rm -rf "$staging"
if [ "$identity" != "-" ]; then
  codesign --force --timestamp --sign "$identity" "$image"
fi
if [ -n "${APPLE_NOTARY_PROFILE:-}" ]; then
  echo "==> Notarizing the disk image"
  xcrun notarytool submit "$image" --keychain-profile "$APPLE_NOTARY_PROFILE" --wait
  xcrun stapler staple "$image"
fi
hdiutil verify "$image" >/dev/null
echo "Wrote $app and $image"
