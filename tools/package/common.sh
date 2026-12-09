#!/bin/bash
# Shared by the packaging scripts for macOS and Linux. Sourced, not run.

repository_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
icons="$repository_root/crates/rg_app/icons"
output_folder="${PACKAGE_OUTPUT:-$repository_root/target/package}"

# The application version: the version of the rg_app crate.
app_version() {
  sed -n 's/^version *= *"\([^"]*\)".*/\1/p' "$repository_root/crates/rg_app/Cargo.toml" | head -n 1
}

# Builds the application in release mode, for `$1` when a target triple is given. UPDATE_FEED
# (owner/repository), when set, is read by the compiler and names where updates come from; set and
# empty, it builds without update checks.
build_release() {
  if [ $# -gt 0 ]; then
    (cd "$repository_root" && cargo build --release --locked -p rg_app --target "$1")
  else
    (cd "$repository_root" && cargo build --release --locked -p rg_app)
  fi
}

# Runs `$1 mcp` with an empty home folder and checks that it says, in one line on standard error,
# that the application is not running, and prints nothing on standard output. The empty home keeps
# the bridge away from the person's own application folder.
check_bridge_error_line() {
  local program="$1" folder stdout stderr status
  folder="$(mktemp -d)"
  stdout="$folder/stdout"
  stderr="$folder/stderr"
  status=0
  HOME="$folder" XDG_DATA_HOME="$folder" "$program" mcp >"$stdout" 2>"$stderr" </dev/null || status=$?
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
