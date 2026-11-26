"""Second icon batch — these read as the hardware the app drives, not as UI
progress indicators: fan ring, ARGB strip, bulb, control dial, light beam.
"""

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
                # clamp: near-zero coverage divides up past 255
                px[py][pxx] = (
                    min(255, int(acc[0] / m / c)),
                    min(255, int(acc[1] / m / c)),
                    min(255, int(acc[2] / m / c)),
                    min(255, int(a)),
                )
    return px


# F — case fan with a lit ring
def design_fan(x, y, size):
    c = size / 2.0
    d = math.hypot(x - c, y - c)
    outer = size * 0.34
    inner = size * 0.255
    if inner <= d <= outer:
        return AMBER
    if d <= size * 0.075:
        return INK1
    if size * 0.09 <= d <= inner * 0.98:
        ang = (math.atan2(y - c, x - c) + math.tau) % math.tau
        blade = math.tau / 5.0
        if (ang % blade) < blade * 0.52:
            return INK2
    return BG


# G — addressable strip with three colour zones
def design_strip(x, y, size):
    x0 = size * 0.14
    x1 = size * 0.86
    y0 = size * 0.40
    y1 = size * 0.60
    if not cov_round_rect(x, y, x0, y0, x1, y1, size * 0.09):
        return BG
    t = (x - x0) / (x1 - x0)
    if t < 0.34:
        return AMBER
    if t < 0.67:
        return MAGENTA
    return BLUE


# H — bulb with a lit filament
def design_bulb(x, y, size):
    c = size * 0.5
    cy = size * 0.44
    r = size * 0.24
    d = math.hypot(x - c, y - cy)
    if d <= r:
        # filament: a zigzag band through the middle
        if abs(y - cy) < size * 0.045 and abs(x - c) < r * 0.62:
            return AMBER
        return (0x16, 0x1A, 0x22)
    if r < d <= r * 1.10:
        return INK1
    # base
    if (
        size * 0.42 < y < size * 0.70
        and abs(x - c) < size * 0.13
    ):
        return INK1
    return BG


# I — control dial with a lit arc
def design_dial(x, y, size):
    c = size / 2.0
    d = math.hypot(x - c, y - c)
    outer = size * 0.34
    if d <= outer:
        ang = (math.degrees(math.atan2(y - c, x - c)) + 360.0) % 360.0
        if d > outer * 0.80:
            return AMBER if 180.0 <= ang <= 320.0 else INK1
        # pointer
        if ang >= 305.0 or ang <= 315.0:
            if d > outer * 0.30:
                return AMBER
        return (0x14, 0x18, 0x20)
    return BG


# J — bar casting a light cone
def design_beam(x, y, size):
    bar_y0 = size * 0.26
    bar_y1 = size * 0.38
    bx0 = size * 0.30
    bx1 = size * 0.70
    if cov_round_rect(x, y, bx0, bar_y0, bx1, bar_y1, size * 0.05):
        return AMBER
    if y > bar_y1:
        t = (y - bar_y1) / (size * 0.52)
        half = (size * 0.20) + t * (size * 0.18)
        if abs(x - size / 2.0) < half:
            fade = max(0.0, min(1.0, 1.0 - t))
            base = AMBER
            return (
                int(base[0] * fade + BG[0] * (1 - fade)),
                int(base[1] * fade + BG[1] * (1 - fade)),
                int(base[2] * fade + BG[2] * (1 - fade)),
            )
    return BG


DESIGNS = [
    ("F-fan", design_fan),
    ("G-strip", design_strip),
    ("H-bulb", design_bulb),
    ("I-dial", design_dial),
    ("J-beam", design_beam),
]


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
    big, small, gap = 200, 40, 24
    w = gap + len(DESIGNS) * (big + gap)
    h = gap + big + gap + small + gap
    sheet = [[(0x18, 0x1A, 0x20, 255)] * w for _ in range(h)]
    for idx, (_, fn) in enumerate(DESIGNS):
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