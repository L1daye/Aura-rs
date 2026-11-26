"""Render icon candidates as one contact sheet: 5 designs, 256 px and 32 px each."""

import struct
import sys
import zlib

BG = (0x0B, 0x0D, 0x14)
AMBER = (0xF0, 0xB4, 0x62)
AMBER_DIM = (0xA8, 0x7C, 0x45)
INK1 = (0x24, 0x2A, 0x36)
INK2 = (0x1B, 0x20, 0x2A)


def cov_round_rect(x, y, x0, y0, x1, y1, r):
    if r > min(x1 - x0, y1 - y0) / 2.0:
        r = min(x1 - x0, y1 - y0) / 2.0
    cx = min(max(x, x0 + r), x1 - r)
    cy = min(max(y, y0 + r), y1 - r)
    dx = x - cx
    dy = y - cy
    return dx * dx + dy * dy <= r * r


def cov_circle(x, y, cx, cy, r):
    dx = x - cx
    dy = y - cy
    return dx * dx + dy * dy <= r * r


def paint(size, fn):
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
                    col = fn(x, y, size)
                    acc[0] += col[0]
                    acc[1] += col[1]
                    acc[2] += col[2]
                    acc[3] += 255.0
            m = ss * ss
            a = acc[3] / m
            if a > 0:
                c = a / 255.0
                px[py][pxx] = (
                    int(acc[0] / m / c),
                    int(acc[1] / m / c),
                    int(acc[2] / m / c),
                    int(a),
                )
    return px


def design_bars(x, y, size):
    n = 5
    side = size * 0.78
    pad = (size - side) / 2.0
    gap = side * 0.11
    w = (side - gap * (n - 1)) / n
    h = side * 0.62
    y0 = (size - h) / 2.0
    ramp = [AMBER, AMBER_DIM, INK1, INK2, INK2]
    for i, c in enumerate(ramp):
        x0 = pad + i * (w + gap)
        if cov_round_rect(x, y, x0, y0, x0 + w, y0 + h, min(h, w) * 0.32):
            return c
    return BG


def design_orb(x, y, size):
    c = size / 2.0
    r = size * 0.20
    d = ((x - c) ** 2 + (y - c) ** 2) ** 0.5
    if d <= r:
        return AMBER
    if r * 1.55 <= d <= r * 1.68:
        return INK1
    return BG


def design_tri(x, y, size):
    dots = [(0.34, AMBER, 0.135), (0.50, AMBER_DIM, 0.105), (0.645, INK1, 0.075)]
    for cx, col, rr in dots:
        if cov_circle(x, y, size * cx, size * (1.0 - cx + 0.16), size * rr):
            return col
    return BG


def design_ring(x, y, size):
    import math

    c = size / 2.0
    d = math.hypot(x - c, y - c)
    outer = size * 0.30
    inner = size * 0.19
    if inner <= d <= outer:
        ang = (math.degrees(math.atan2(y - c, x - c)) + 360.0) % 360.0
        # 270 degree arc lit, the remainder dim
        return AMBER if ang <= 270.0 else INK1
    return BG


def design_wave(x, y, size):
    import math

    n = 5
    side = size * 0.74
    pad = (size - side) / 2.0
    gap = side * 0.12
    w = (side - gap * (n - 1)) / n
    heights = [0.26, 0.44, 0.62, 0.40, 0.24]
    cols = [AMBER, AMBER, AMBER_DIM, INK1, INK2]
    for i in range(n):
        h = side * heights[i]
        y0 = (size - h) / 2.0
        x0 = pad + i * (w + gap)
        if cov_round_rect(x, y, x0, y0, x0 + w, y0 + h, min(h, w) * 0.32):
            return cols[i]
    return BG


DESIGNS = [
    ("A-bars", design_bars),
    ("B-orb", design_orb),
    ("C-tri", design_tri),
    ("D-ring", design_ring),
    ("E-wave", design_wave),
]


def chunk(tag, data):
    return (
        struct.pack(">I", len(data))
        + tag
        + data
        + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    )


def png(px):
    size = len(px)
    width = len(px[0]) if px else 0
    raw = b""
    for row in px:
        raw += b"\x00"
        for (r, g, b, a) in row:
            raw += bytes((r, g, b, a))
    ihdr = struct.pack(">IIBBBBB", width, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def main(out):
    big = 200
    small = 40
    gap = 24
    w = gap + len(DESIGNS) * (big + gap)
    h = gap + big + gap + small + gap
    sheet = [[(0x18, 0x1A, 0x20, 255)] * w for _ in range(h)]

    for idx, (name, fn) in enumerate(DESIGNS):
        ox = gap + idx * (big + gap)
        for size, oy in ((big, gap), (small, gap + big + gap)):
            px = paint(size, fn)
            for y in range(size):
                for x in range(size):
                    r, g, b, a = px[y][x]
                    if a == 0:
                        continue
                    sheet[oy + y][ox + x] = (r, g, b, 255)
    with open(out, "wb") as f:
        f.write(png(sheet))
    print(f"wrote {out} ({w}x{h})")


if __name__ == "__main__":
    main(sys.argv[1])