#!/usr/bin/env python3
"""Regenerate scripts/macos/dmg-assets/background.png (Pillow)."""
from __future__ import annotations

from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

W, H = 660, 420
OUT = Path(__file__).with_name("background.png")


def main() -> None:
    bg_top = (28, 34, 40)
    bg_bot = (18, 22, 26)
    accent = (62, 140, 128)
    muted = (160, 170, 178)
    title = (236, 240, 242)

    img = Image.new("RGB", (W, H), bg_bot)
    draw = ImageDraw.Draw(img)
    for y in range(H):
        t = y / (H - 1)
        c = tuple(int(bg_top[i] * (1 - t) + bg_bot[i] * t) for i in range(3))
        draw.line([(0, y), (W, y)], fill=c)

    for r in range(80, 360, 40):
        draw.ellipse(
            [W // 2 - r, H // 2 - r + 40, W // 2 + r, H // 2 + r + 40],
            outline=accent,
            width=1,
        )

    ax0, ay, ax1 = 230, 165, 430
    draw.line([(ax0, ay), (ax1, ay)], fill=accent, width=3)
    draw.polygon([(ax1, ay), (ax1 - 14, ay - 8), (ax1 - 14, ay + 8)], fill=accent)

    try:
        font_title = ImageFont.truetype(
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf", 22
        )
        font_body = ImageFont.truetype(
            "/System/Library/Fonts/Supplemental/Arial.ttf", 13
        )
        font_small = ImageFont.truetype(
            "/System/Library/Fonts/Supplemental/Arial.ttf", 11
        )
    except OSError:
        font_title = ImageFont.load_default()
        font_body = font_title
        font_small = font_title

    draw.text(
        (W // 2, 36),
        "Notion Time Tracker",
        fill=title,
        font=font_title,
        anchor="mt",
    )
    draw.text(
        (W // 2, 64),
        "Glissez l’app dans Applications  ·  Drag the app into Applications",
        fill=muted,
        font=font_body,
        anchor="mt",
    )
    draw.text((140, 280), "App", fill=muted, font=font_small, anchor="mt")
    draw.text((500, 280), "Applications", fill=muted, font=font_small, anchor="mt")
    draw.text(
        (W // 2, 380),
        "Puis ouvrez depuis Applications — icône dans la barre des menus (pas le Dock)",
        fill=muted,
        font=font_small,
        anchor="mt",
    )
    draw.text(
        (W // 2, 398),
        "Then open from Applications — look in the menu bar (not the Dock)",
        fill=muted,
        font=font_small,
        anchor="mt",
    )

    img.save(OUT, "PNG", optimize=True)
    print(f"wrote {OUT} ({OUT.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
