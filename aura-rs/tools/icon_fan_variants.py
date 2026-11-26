"""Fan-ring icon variants: same subject, different treatments."""

import math
import struct
import sys
import zlib

BG = (0x0B, 0x0D, 0x14)
AMBER = (0xF0, 0xB4, 0x62)
AMBER_DIM = (0xA8, 0x7C, 0x45)
INK1 = (0x24, 0x2A, 0x36)
INK2 = (0x17, 0x1B, 0x24)
INK3 = (0x33, 0x3A, 0x48)
MAGENTA = (0xC9, 0x6B, 0xA8)
BLUE = (0x5E, 0xA8, 0xFF)


def cov_round_rect(x, y, x0, y0, x1, y1, r):
    r = min(r, min(x1 - x0, y1 - y0) / 2.0)
    cx = min(max(x, x0 + r), x1 - r)
    cy = min(max(y, y0 + r), y1 - r)
    dx = x - cx
    dy = y - cy
    return dx * dx + dy * dy <= r * r


def gradient_hue(ang_deg):
    """Amber -> magenta -> blue across 0..360."""
    if ang_deg < 120:
        a = ang_deg / 120.0
        return (
            int(AMBER[0] + (MAGENTA[0] - AMBER[0]) * a),
            int(AMBER[1] + (MAGENTA[1] - AMBER[1]) * a),
            int(AMBER[2] + (MAGENTA[2] - AMBER[2]) * a),
        )
    if ang_deg < 240:
        a = (ang_deg - 120) / 120.0
        return (
            int(MAGENTA[0] + (BLUE[0] - MAGENTA[0]) * a),
            int(MAGENTA[1] + (BLUE[1] - MAGENTA[1]) * a),
            int(MAGENTA[2] + (BLUE[2] - MAGENTA[2]) * a),
        )
    a = (ang_deg - 240) / 120.0
    return (
        int(BLUE[0] + (AMBER[0] - BLUE[0]) * a),
        int(BLUE[1] + (AMBER[1] - BLUE[1]) * a),
        int(BLUE[2] + (AMBER[2] - BLUE[2]) * a),
    )


def fan(x, y, size, blades=5, filled=True, gradient=False, gap_deg=0.0, invert=False):
    c = size / 2.0
    d = math.hypot(x - c, y - c)
    ang = (math.degrees(math.atan2(y - c, x - c)) + 360.0) % 360.0
    outer = size * 0.335
    inner = size * 0.255
    hub = size * 0.075
    ring_col = gradient_hue(ang) if gradient else (AMBER if not invert else AMBER_DIM)
    blade_col = INK2 if not invert else AMBER
    hub_col = AMBER_DIM if not invert else INK1

    if gap_deg > 0 and ang < gap_deg:
        # the gap cuts the ring only
        if inner <= d <= outer:
            return BG

    if inner <= d <= outer:
        return ring_col
    if d <= hub:
        return hub_col
    if hub < d < inner * 0.985:
        step = 360.0 / blades
        pos = ang % step
        if filled:
            if pos < step * 0.55:
                return blade_col
        else:
            # outline: thin band along both edges of the wedge
            edge = min(pos, abs(step - pos))
            if edge < 1.6 and d > hub * 1.2:
                return INK3 if not invert else AMBER
    return BG


VARIANTS = [
    ("K1 five-blade", lambda x, y, s: fan(x, y, s, blades=5)),
    ("K2 three-blade", lambda x, y, s: fan(x, y, s, blades=3)),
    ("K3 outline", lambda x, y, s: fan(x, y, s, blades=3, filled=False)),
    ("K4 gapped ring", lambda x, y, s: fan(x, y, s, blades=3, gap_deg=52.0)),
    ("K5 gradient ring", lambda x, y, s: fan(x, y, s, blades=3, gradient=True)),
    ("K6 inverted", lambda x, y, s: fan(x, y, s, blades=3, invert=True)),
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
    big, small, gap = 180, 40, 20
    w = gap + len(VARIANTS) * (big + gap)
    h = gap + big + gap + small + gap
    sheet = [[(0x18, 0x1A, 0x20, 255)] * w for _ in range(h)]
    for idx, (_, fn) in enumerate(VARIANTS):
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