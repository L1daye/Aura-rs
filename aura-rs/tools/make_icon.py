"""Generate icon.ico — a case fan with a lit ARGB ring (variant K2).

Three blades, solid amber ring, amber hub. Fewer blades than a real fan on
purpose: at 16 px five wedges turn into noise, three still read.
"""

import math
import struct
import sys
import zlib

BG = (0x0B, 0x0D, 0x14)
AMBER = (0xF0, 0xB4, 0x62)
INK1 = (0x24, 0x2A, 0x36)
MAGENTA = (0xC9, 0x6B, 0xA8)
BLUE = (0x5E, 0xA8, 0xFF)


def cov_round_rect(x, y, x0, y0, x1, y1, r):
    r = min(r, min(x1 - x0, y1 - y0) / 2.0)
    cx = min(max(x, x0 + r), x1 - r)
    cy = min(max(y, y0 + r), y1 - r)
    dx = x - cx
    dy = y - cy
    return dx * dx + dy * dy <= r * r


def hue_at(ang_deg):
    if ang_deg < 120:
        a, p, q = ang_deg / 120.0, AMBER, MAGENTA
    elif ang_deg < 240:
        a, p, q = (ang_deg - 120) / 120.0, MAGENTA, BLUE
    else:
        a, p, q = (ang_deg - 240) / 120.0, BLUE, AMBER
    return (
        int(p[0] + (q[0] - p[0]) * a),
        int(p[1] + (q[1] - p[1]) * a),
        int(p[2] + (q[2] - p[2]) * a),
    )


def fan(x, y, size):
    c = size / 2.0
    d = math.hypot(x - c, y - c)
    ang = math.degrees(math.atan2(y - c, x - c)) % 360.0
    # small sizes get a thicker ring, or it disappears when downsampled
    if size <= 40:
        outer, inner = size * 0.365, size * 0.195
    else:
        outer, inner = size * 0.335, size * 0.255
    hub = size * 0.075
    if inner <= d <= outer:
        return hue_at(ang)
    if d <= hub:
        return AMBER
    if hub < d < inner * 0.985:
        if (ang % 120.0) < 66.0:
            return INK1
    return BG


def paint(size):
    ss = 4
    px = [[(0, 0, 0, 0)] * size for _ in range(size)]
    r = size * 0.22
    for py in range(size):
        for pxx in range(size):
            acc = [0.0, 0.0, 0.0, 0.0]
            for sy in range(ss):
                for sx in range(ss):
                    x = pxx + (sx + 0.5) / ss
                    y = py + (sy + 0.5) / ss
                    if not cov_round_rect(x, y, 0, 0, size, size, r):
                        continue
                    col = fan(x, y, size)
                    acc[0] += col[0]
                    acc[1] += col[1]
                    acc[2] += col[2]
                    acc[3] += 255.0
            m = ss * ss
            a = acc[3] / m
            if a > 0:
                cv = a / 255.0
                px[py][pxx] = (
                    min(255, max(0, int(acc[0] / m / cv))),
                    min(255, max(0, int(acc[1] / m / cv))),
                    min(255, max(0, int(acc[2] / m / cv))),
                    min(255, max(0, int(a))),
                )
    return px


def chunk(tag, data):
    return (
        struct.pack(">I", len(data))
        + tag
        + data
        + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    )


def png_bytes(px):
    size = len(px)
    raw = b""
    for row in px:
        raw += b"\x00"
        for (r, g, b, a) in row:
            raw += bytes((r, g, b, a))
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def main(out, preview=None):
    sizes = [16, 32, 48, 256]
    images = [(s, png_bytes(paint(s))) for s in sizes]

    header = struct.pack("<HHH", 0, 1, len(images))
    entries = b""
    offset = 6 + 16 * len(images)
    blob = b""
    for s, data in images:
        entries += struct.pack(
            "<BBBBHHII",
            0 if s >= 256 else s,
            0 if s >= 256 else s,
            0,
            0,
            1,
            32,
            len(data),
            offset,
        )
        blob += data
        offset += len(data)

    with open(out, "wb") as f:
        f.write(header + entries + blob)
    print(f"wrote {out}")
    if preview:
        with open(preview, "wb") as f:
            f.write(images[-1][1])
        print(f"wrote {preview}")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None)