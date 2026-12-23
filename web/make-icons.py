#!/usr/bin/env python3
"""Draws Next's icons, the ones a phone shows once the page is added to the home screen.

Run it from the repository root; it writes web/icons/*.png. There is no image library here on
purpose: a solid square, a white "N" and zlib are all an app icon needs, and it means the icons can be
redrawn anywhere, with nothing to install.

    python3 web/make-icons.py
"""

import struct
import zlib
from pathlib import Path

# The primary colour of the interface, assets/next.css.
BACKGROUND = (0x3D, 0x5B, 0xB8)
FOREGROUND = (0xFF, 0xFF, 0xFF)


def letter_n(size: int) -> list[list[bool]]:
    """A capital N: two uprights and the diagonal between them."""
    margin = size * 0.26
    width = size - 2 * margin
    stroke = max(2.0, size * 0.085)
    left = margin
    right = size - margin - stroke
    mask = [[False] * size for _ in range(size)]
    for y in range(size):
        for x in range(size):
            if not (margin <= y <= size - margin):
                continue
            upright = left <= x <= left + stroke or right <= x <= right + stroke
            # The diagonal walks from the top of the left upright to the bottom of the right one.
            progress = (y - margin) / max(1.0, width)
            centre = left + progress * (right - left)
            diagonal = abs(x - centre) <= stroke * 0.72
            mask[y][x] = upright or diagonal
    return mask


def png(size: int, path: Path) -> None:
    mask = letter_n(size)
    rows = bytearray()
    for y in range(size):
        rows.append(0)  # filter: none
        for x in range(size):
            red, green, blue = FOREGROUND if mask[y][x] else BACKGROUND
            rows += bytes((red, green, blue, 255))

    def chunk(kind: bytes, payload: bytes) -> bytes:
        return (
            struct.pack(">I", len(payload))
            + kind
            + payload
            + struct.pack(">I", zlib.crc32(kind + payload) & 0xFFFFFFFF)
        )

    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(bytes(rows), 9))
        + chunk(b"IEND", b"")
    )


if __name__ == "__main__":
    out = Path(__file__).resolve().parent / "icons"
    out.mkdir(parents=True, exist_ok=True)
    for size in (180, 192, 512):
        png(size, out / f"next-{size}.png")
        print(f"web/icons/next-{size}.png")
