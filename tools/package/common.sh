#!/bin/bash
# Shared by the packaging scripts for macOS and Linux. Sourced, not run.

repository_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
desktop_app="$repository_root/apps/desktop"
output_folder="${PACKAGE_OUTPUT:-$repository_root/build/packages}"

# The application version: the one value in pubspec.yaml, without the build number.
app_version() {
  sed -n 's/^version: *\([^+ ]*\).*/\1/p' "$desktop_app/pubspec.yaml" | head -n 1
}

# The `--dart-define` that turns update checks on, when UPDATE_FEED (owner/repository) is set.
update_feed_define() {
  if [ -n "${UPDATE_FEED:-}" ]; then
    echo "--dart-define=UPDATE_FEED=$UPDATE_FEED"
  fi
}

# Runs the bridge from `$1` with an empty data folder and checks that it says, in one line on
# standard error, that the app is not running, and prints nothing on standard output.
check_bridge_error_line() {
  local bridge="$1" folder stdout stderr status
  folder="$(mktemp -d)"
  stdout="$folder/stdout"
  stderr="$folder/stderr"
  status=0
  "$bridge" mcp --folder "$folder" >"$stdout" 2>"$stderr" </dev/null || status=$?
  if [ "$status" -ne 1 ] || [ -s "$stdout" ] || [ "$(wc -l <"$stderr" | tr -d ' ')" != 1 ] \
    || ! grep -q "not running" "$stderr"; then
    echo "The bridge did not fail the way it should without a running app (status $status):" >&2
    cat "$stderr" >&2
    rm -rf "$folder"
    return 1
  fi
  echo "Bridge without a running app: $(cat "$stderr")"
  rm -rf "$folder"
}
