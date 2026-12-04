#!/usr/bin/env python3
"""Regenerates the application icons of every platform from the design export.

Source: design/app-icon/app-icon-1024.png (local design export, not versioned).
Output (committed): the macOS AppIcon.appiconset and the Windows app_icon.ico of the desktop
and gallery apps, and the Linux PNGs of the desktop app (apps/desktop/linux/icons/).
Needs Pillow: python3 -m pip install pillow.
"""

from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "design" / "app-icon" / "app-icon-1024.png"
MACOS_SIZES = [16, 32, 64, 128, 256, 512, 1024]
WINDOWS_SIZES = [16, 24, 32, 48, 64, 128, 256]
LINUX_SIZES = [128, 256, 512]


def resized(source: Image.Image, size: int) -> Image.Image:
    return source.resize((size, size), Image.Resampling.LANCZOS)


def main() -> None:
    source = Image.open(SOURCE).convert("RGBA")
    if source.size != (1024, 1024):
        raise SystemExit(f"{SOURCE} must be 1024x1024, it is {source.size}")
    for app in ("desktop", "gallery"):
        base = ROOT / "apps" / app
        appiconset = base / "macos" / "Runner" / "Assets.xcassets" / "AppIcon.appiconset"
        for size in MACOS_SIZES:
            resized(source, size).save(appiconset / f"app_icon_{size}.png")
        resized(source, 256).save(
            base / "windows" / "runner" / "resources" / "app_icon.ico",
            sizes=[(size, size) for size in WINDOWS_SIZES],
        )
    linux = ROOT / "apps" / "desktop" / "linux" / "icons"
    linux.mkdir(exist_ok=True)
    for size in LINUX_SIZES:
        resized(source, size).save(linux / f"resume-generator-{size}.png")


if __name__ == "__main__":
    main()
