#!/usr/bin/env python3
"""Regenerates the application icons of every platform from one 1024 x 1024 PNG.

Usage: python3 tools/icons/generate.py path/to/icon-1024.png
Output (committed): the macOS AppIcon.appiconset, the Windows app_icon.ico and the Linux
PNGs (apps/desktop/linux/icons/).
Needs Pillow: python3 -m pip install pillow.
"""

import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
MACOS_SIZES = [16, 32, 64, 128, 256, 512, 1024]
WINDOWS_SIZES = [16, 24, 32, 48, 64, 128, 256]
LINUX_SIZES = [128, 256, 512]


def resized(source: Image.Image, size: int) -> Image.Image:
    return source.resize((size, size), Image.Resampling.LANCZOS)


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: python3 tools/icons/generate.py path/to/icon-1024.png")
    path = Path(sys.argv[1])
    source = Image.open(path).convert("RGBA")
    if source.size != (1024, 1024):
        raise SystemExit(f"{path} must be 1024x1024, it is {source.size}")
    base = ROOT / "apps" / "desktop"
    appiconset = base / "macos" / "Runner" / "Assets.xcassets" / "AppIcon.appiconset"
    for size in MACOS_SIZES:
        resized(source, size).save(appiconset / f"app_icon_{size}.png")
    resized(source, 256).save(
        base / "windows" / "runner" / "resources" / "app_icon.ico",
        sizes=[(size, size) for size in WINDOWS_SIZES],
    )
    linux = base / "linux" / "icons"
    linux.mkdir(exist_ok=True)
    for size in LINUX_SIZES:
        resized(source, size).save(linux / f"resume-generator-{size}.png")


if __name__ == "__main__":
    main()
