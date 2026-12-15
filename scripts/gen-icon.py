#!/usr/bin/env python3
"""Generate a simple 512x512 PNG source icon without third-party packages."""
import struct
import zlib
from pathlib import Path


def chunk(tag: bytes, data: bytes) -> bytes:
    return (
        struct.pack(">I", len(data))
        + tag
        + data
        + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    )


def make_icon(path: Path, size: int = 512) -> None:
    rows = []
    for y in range(size):
        row = bytearray([0])  # filter type: None
        for x in range(size):
            # Soft blue gradient with a white rounded-ish reading mark.
            t = (x + y) / (2 * size)
            r = int(37 + 27 * t)
            g = int(99 + 44 * t)
            b = int(235 - 35 * t)
            if (size * 0.28 < x < size * 0.72) and (size * 0.35 < y < size * 0.65):
                if (size * 0.32 < x < size * 0.68) and (size * 0.39 < y < size * 0.61):
                    r, g, b = 250, 250, 255
            row.extend((r, g, b, 255))
        rows.append(bytes(row))

    raw = b"".join(rows)
    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 9))
    png += chunk(b"IEND", b"")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(png)


if __name__ == "__main__":
    target = Path(__file__).resolve().parents[1] / "assets" / "app-icon.png"
    make_icon(target)
    print(target)
