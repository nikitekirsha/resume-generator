#!/bin/bash
# Builds the macOS release and packs it as build/packages/Resume-Generator-<version>-macos.dmg.
#
# Steps: the stdio bridge (`resume-generator`, crate rg_mcp) for arm64 and x86_64, joined into one
# universal binary; `flutter build macos --release` (which builds the Rust library for both
# architectures through cargokit); the bridge copied next to the app's executable; signing; a
# disk image with a link to Applications; notarization.
#
# Without any certificate the app and the bridge are signed ad hoc and the image is unsigned.
# Environment:
#   APPLE_SIGNING_IDENTITY  "Developer ID Application: Name (TEAMID)": signs with the hardened
#                           runtime and a secure timestamp, the bridge and the frameworks too.
#   APPLE_NOTARY_PROFILE    a `notarytool store-credentials` profile name: notarizes the app and
#                           the image and staples the tickets (needs APPLE_SIGNING_IDENTITY).
#   UPDATE_FEED             owner/repository: turns update checks on in this build.
#   PACKAGE_OUTPUT          where the image goes (default build/packages).
set -euo pipefail
# shellcheck source=tools/package/common.sh
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

version="$(app_version)"
product="Resume Generator"
targets=(aarch64-apple-darwin x86_64-apple-darwin)
identity="${APPLE_SIGNING_IDENTITY:--}"
entitlements="$desktop_app/macos/Runner/Release.entitlements"
app="$desktop_app/build/macos/Build/Products/Release/$product.app"
work="$repository_root/build/package-macos"
image="$output_folder/Resume-Generator-$version-macos.dmg"

sign() {
  if [ "$identity" = "-" ]; then
    codesign --force --options runtime --sign - "$@"
  else
    codesign --force --options runtime --timestamp --sign "$identity" "$@"
  fi
}

# In core/, so the targets go to the toolchain that core/rust-toolchain.toml pins.
for target in "${targets[@]}"; do
  (cd "$repository_root/core" && rustup target add "$target" >/dev/null)
done

echo "==> Bridge"
rm -rf "$work"
mkdir -p "$work" "$output_folder"
for target in "${targets[@]}"; do
  (cd "$repository_root/core" && cargo build --release --locked -p rg_mcp --bin resume-generator --target "$target")
done
lipo -create -output "$work/resume-generator" \
  "$repository_root/core/target/aarch64-apple-darwin/release/resume-generator" \
  "$repository_root/core/target/x86_64-apple-darwin/release/resume-generator"

echo "==> Application"
# shellcheck disable=SC2046
(cd "$desktop_app" && flutter build macos --release $(update_feed_define))
cp "$work/resume-generator" "$app/Contents/MacOS/resume-generator"
check_bridge_error_line "$app/Contents/MacOS/resume-generator"

echo "==> Signing ($([ "$identity" = "-" ] && echo "ad hoc" || echo "$identity"))"
while IFS= read -r nested; do
  sign "$nested"
done < <(find "$app/Contents/Frameworks" -maxdepth 1 \( -name '*.framework' -o -name '*.dylib' \) 2>/dev/null)
sign "$app/Contents/MacOS/resume-generator"
sign --entitlements "$entitlements" "$app"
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
# A copy of the app left in the build folder would show up in Launchpad and Spotlight.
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
echo "Wrote $image"
