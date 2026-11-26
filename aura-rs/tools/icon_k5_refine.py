"""K5 (gradient ring) refinements, compared at 200 / 32 / 16 px."""

import math
import struct
import sys
import zlib

BG = (0x0B, 0x0D, 0x14)
AMBER = (0xF0, 0xB4, 0x62)
AMBER_DIM = (0xA8, 0x7C, 0x45)
INK1 = (0x24, 0x2A, 0x36)
INK2 = (0x17, 0x1B, 0x24)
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
        a = ang_deg / 120.0
        p, q = AMBER, MAGENTA
    elif ang_deg < 240:
        a = (ang_deg - 120) / 120.0
        p, q = MAGENTA, BLUE
    else:
        a = (ang_deg - 240) / 120.0
        p, q = BLUE, AMBER
    return (
        int(p[0] + (q[0] - p[0]) * a),
        int(p[1] + (q[1] - p[1]) * a),
        int(p[2] + (q[2] - p[2]) * a),
    )


def ring(x, y, size, blades, hub_col, blade_col, adaptive):
    c = size / 2.0
    d = math.hypot(x - c, y - c)
    ang = math.degrees(math.atan2(y - c, x - c)) % 360.0

    # small sizes get a thicker ring so it survives downsampling
    if adaptive and size <= 40:
        outer, inner = size * 0.365, size * 0.195
    else:
        outer, inner = size * 0.335, size * 0.255
    hub = size * 0.075

    if inner <= d <= outer:
        return hue_at(ang)
    if d <= hub:
        return hub_col
    if hub < d < inner * 0.985:
        step = 360.0 / blades
        if (ang % step) < step * 0.55:
            return blade_col
    return BG


VARIANTS = [
    ("M1 base", lambda x, y, s: ring(x, y, s, 3, AMBER_DIM, INK2, False)),
    ("M2 +hub/blades", lambda x, y, s: ring(x, y, s, 3, AMBER, INK1, False)),
    ("M3 +adaptive", lambda x, y, s: ring(x, y, s, 3, AMBER, INK1, True)),
    ("M4 four blades", lambda x, y, s: ring(x, y, s, 4, AMBER, INK1, True)),
]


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


def png(px):
    h = len(px)
    w = len(px[0]) if px else 0
    raw = b""
    for row in px:
        raw += b"\x00"
        for (r, g, b, a) in row:
            raw += bytes((r, g, b, a))
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def main(out):
    big, mid, tiny, gap = 180, 32, 16, 20
    col_w = big + gap
    w = gap + len(VARIANTS) * col_w
    h = gap + big + gap + mid + gap + tiny + gap
    sheet = [[(0x18, 0x1A, 0x20, 255)] * w for _ in range(h)]
    for idx, (_, fn) in enumerate(VARIANTS):
        ox = gap + idx * col_w
        oy = gap
        for size in (big, mid, tiny):
            px = paint(size, fn)
            for y in range(size):
                for x in range(size):
                    r, g, b, a = px[y][x]
                    if a == 0:
                        continue
                    sheet[oy + y][ox + x] = (r, g, b, 255)
            oy += size + gap
    with open(out, "wb") as f:
        f.write(png(sheet))
    print(f"wrote {out} ({w}x{h})")


if __name__ == "__main__":
    main(sys.argv[1])