#!/bin/sh
# Runs the external text extractors over PDFs and checks what a screening system would receive.
#
#   tools/ats-check/run.sh target/ats/resume.pdf [more.pdf ...]
#
# Every PDF needs a <name>.json next to it with the expected content (written by the rg_export
# `ats_check` test). Creates tools/ats-check/.venv on first use with `python3` from PATH, or with
# the Python that ATS_CHECK_PYTHON names.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
venv="$here/.venv"
python="${ATS_CHECK_PYTHON:-python3}"

if [ ! -x "$venv/bin/python" ]; then
    "$python" -m venv "$venv"
    "$venv/bin/python" -m pip install --quiet --upgrade pip
    "$venv/bin/python" -m pip install --quiet -r "$here/requirements.txt"
fi

exec "$venv/bin/python" "$here/check.py" "$@"
