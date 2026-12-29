#!/usr/bin/env python3
"""Extracts text from PDFs with several independent extractors and checks the result.

Usage: check.py [--show-text] file.pdf [file.pdf ...]

Each PDF needs file.json beside it:
  {"name", "email", "phone", "linkedin",
   "headings": [...], "entries": [{"title", "dates"}, ...], "order": [...]}
where "order" lists the headings and entry titles in the expected reading order.

Prints one table per PDF (rows: checks, columns: extractors), then the details and the
extracted text of every failure. Exits with 1 if any check failed.
"""

import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

POPPLER_FALLBACK = "/opt/homebrew/bin"
LIGATURES = {chr(c) for c in range(0xFB00, 0xFB07)}


def poppler(tool):
    return shutil.which(tool) or str(Path(POPPLER_FALLBACK) / tool)


def run_poppler(args, pdf):
    result = subprocess.run(
        [poppler("pdftotext"), *args, str(pdf), "-"],
        capture_output=True,
        check=True,
    )
    return result.stdout.decode("utf-8", "replace")


def pdftotext_layout(pdf):
    return run_poppler(["-layout"], pdf)


def pdftotext_raw(pdf):
    return run_poppler(["-raw"], pdf)


def pdfminer_text(pdf):
    from pdfminer.high_level import extract_text

    return extract_text(str(pdf))


def pdfplumber_text(pdf):
    import pdfplumber

    with pdfplumber.open(str(pdf)) as document:
        return "\n".join((page.extract_text() or "") for page in document.pages)


def pymupdf_text(pdf):
    import fitz

    with fitz.open(str(pdf)) as document:
        return "\n".join(page.get_text("text") for page in document)


def pypdf_text(pdf):
    from pypdf import PdfReader

    return "\n".join((page.extract_text() or "") for page in PdfReader(str(pdf)).pages)


EXTRACTORS = [
    ("pdftotext -layout", pdftotext_layout),
    ("pdftotext -raw", pdftotext_raw),
    ("pdfminer.six", pdfminer_text),
    ("pdfplumber", pdfplumber_text),
    ("PyMuPDF", pymupdf_text),
    ("pypdf", pypdf_text),
]

CHECKS = [
    "name first",
    "email token",
    "phone token",
    "linkedin token",
    "headings whole",
    "no letter runs",
    "order",
    "dates by title",
    "clean chars",
    "texts whole",
]


def normalize(text):
    """Lines with runs of blanks collapsed, empty lines dropped."""
    lines = (re.sub(r"[ \t ]+", " ", line).strip() for line in text.splitlines())
    return [line for line in lines if line]


def token_pattern(value):
    """The value as a clean token: whitespace or text edge on both sides, single blanks."""
    parts = [re.escape(part) for part in value.split()]
    return re.compile(r"(?<!\S)" + r" ".join(parts) + r"(?!\S)")


def find_token(flat, value):
    match = token_pattern(value).search(flat)
    return match


def run_checks(lines, expected):
    """Returns {check: None | failure message} for one extraction."""
    flat = "\n".join(lines)
    results = {}

    first = lines[0] if lines else ""
    results["name first"] = (
        None if expected["name"] in first else f"first line is {first!r}"
    )

    for key, label in (("email", "email token"), ("phone", "phone token"), ("linkedin", "linkedin token")):
        results[label] = (
            None if find_token(flat, expected[key]) else f"{expected[key]!r} is not a clean token"
        )

    missing = [h for h in expected["headings"] if not token_pattern(h).search(flat)]
    results["headings whole"] = None if not missing else f"not found as whole words: {missing}"

    runs = re.findall(r"(?<!\S)(?:\S ){3,}\S(?!\S)", flat)
    results["no letter runs"] = None if not runs else f"letter-spaced runs: {runs[:3]}"

    cursor = 0
    problem = None
    for item in expected["order"]:
        match = token_pattern(item).search(flat, cursor) if item.strip() else None
        if match is None:
            problem = f"{item!r} not found after position {cursor}"
            break
        cursor = match.end()
    results["order"] = problem

    problem = None
    for index, entry in enumerate(expected["entries"]):
        title = token_pattern(entry["title"]).search(flat)
        if title is None:
            problem = f"title {entry['title']!r} not found"
            break
        following = expected["entries"][index + 1]["title"] if index + 1 < len(expected["entries"]) else None
        end = len(flat)
        if following is not None:
            nxt = token_pattern(following).search(flat, title.end())
            end = nxt.start() if nxt else len(flat)
        dates = token_pattern(entry["dates"]).search(flat, title.end(), end)
        if dates is None:
            problem = f"dates {entry['dates']!r} not between {entry['title']!r} and the next entry"
            break
    results["dates by title"] = problem

    bad = sorted(
        {
            f"U+{ord(ch):04X}"
            for ch in flat
            if ch == "�"
            or 0xE000 <= ord(ch) <= 0xF8FF
            or ch in LIGATURES
            or (ord(ch) < 32 and ch not in "\n\t")
        }
    )
    words = " ".join(flat.split())
    broken = [text for text in expected.get("texts", []) if text not in words]
    results["texts whole"] = None if not broken else f"not read as written: {broken}"
    results["clean chars"] = None if not bad else f"bad code points: {bad}"
    return results


def check_fonts(pdf):
    """pdffonts: every font embedded with a ToUnicode map and none of Type 3."""
    result = subprocess.run([poppler("pdffonts"), str(pdf)], capture_output=True, check=True)
    rows = result.stdout.decode().splitlines()[2:]
    problems = []
    for row in rows:
        fields = row.split()
        if len(fields) < 6:
            continue
        uni = fields[-3]
        emb = fields[-5]
        if uni != "yes":
            problems.append(f"{fields[0]}: uni={uni}")
        if emb != "yes":
            problems.append(f"{fields[0]}: emb={emb}")
        if "Type" in row and "Type 3" in row:
            problems.append(f"{fields[0]}: Type 3")
    return rows, problems


def format_table(columns, rows):
    widths = [max(len(str(r[i])) for r in [columns] + rows) for i in range(len(columns))]
    out = []
    for index, row in enumerate([columns] + rows):
        out.append("  ".join(str(cell).ljust(width) for cell, width in zip(row, widths)).rstrip())
        if index == 0:
            out.append("  ".join("-" * width for width in widths))
    return "\n".join(out)


def check_pdf(pdf, show_text):
    expected = json.loads(pdf.with_suffix(".json").read_text(encoding="utf-8"))
    print(f"\n=== {pdf} ({pdf.stat().st_size} bytes)")
    texts, errors, outcomes = {}, {}, {}
    for name, extract in EXTRACTORS:
        try:
            texts[name] = extract(pdf)
            outcomes[name] = run_checks(normalize(texts[name]), expected)
        except Exception as error:  # an extractor crash is a failure of that extractor
            errors[name] = f"{type(error).__name__}: {error}"
            outcomes[name] = {check: errors[name] for check in CHECKS}

    rows = []
    for check in CHECKS:
        rows.append([check] + ["ok" if outcomes[name][check] is None else "FAIL" for name, _ in EXTRACTORS])
    font_rows, font_problems = check_fonts(pdf)
    rows.append(["pdffonts uni=yes", "ok" if not font_problems else "FAIL"] + [""] * (len(EXTRACTORS) - 1))
    print(format_table(["check"] + [name for name, _ in EXTRACTORS], rows))

    failed = False
    for name, _ in EXTRACTORS:
        problems = [(c, m) for c, m in outcomes[name].items() if m is not None]
        if problems:
            failed = True
            print(f"\n-- {name}: {len(problems)} failing")
            for check, message in problems:
                print(f"   {check}: {message}")
        if (problems or show_text) and name in texts:
            print(f"   extracted text ({name}):")
            for line in texts[name].splitlines()[:60]:
                print(f"   | {line!r}")
    if font_problems:
        failed = True
        print("\n-- pdffonts")
        for problem in font_problems:
            print(f"   {problem}")
    return not failed


def main(argv):
    show_text = "--show-text" in argv
    paths = [Path(a) for a in argv if not a.startswith("--")]
    if not paths:
        print(__doc__)
        return 2
    ok = True
    for path in paths:
        ok = check_pdf(path, show_text) and ok
    print("\nall extractors pass" if ok else "\nFAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
