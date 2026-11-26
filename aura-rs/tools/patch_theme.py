"""Monet palettes: turn the fixed surface colours into a switchable theme.

Only the surfaces and the accent change. The three text roles stay constant so
contrast is guaranteed no matter which theme is picked.
"""

import re
import sys

p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")


def rep(old, new, label, count=1):
    global s
    if old not in s:
        print(f"FAIL {label}")
        sys.exit(1)
    s = s.replace(old, new, count)
    print(f"ok   {label}")


# 1) replace the const block with a palette table
old_block = """// --- ink ramp ---------------------------------------------------------------
const RAIL: Color32 = Color32::from_rgb(0x07, 0x08, 0x0d);
const BG: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x14);
const CARD: Color32 = Color32::from_rgb(0x11, 0x14, 0x1c);
const RAISED: Color32 = Color32::from_rgb(0x1a, 0x1e, 0x28);
const TEXT: Color32 = Color32::from_rgb(0xee, 0xf0, 0xf5);
const TEXT2: Color32 = Color32::from_rgb(0xa3, 0xa9, 0xb8);
const MUTED: Color32 = Color32::from_rgb(0x7a, 0x82, 0x96);
const ACCENT: Color32 = Color32::from_rgb(0xf0, 0xb4, 0x62);
"""

new_block = '''// --- palettes ---------------------------------------------------------------
//
// Four surfaces tinted after Monet's palettes. Only the surfaces and the
// accent move: the three text roles stay put so contrast never depends on the
// theme. Accents are picked to stay above 4.5:1 on their own deep surface.

#[derive(Clone, Copy)]
struct Palette {
    name: &'static str,
    rail: Color32,
    bg: Color32,
    card: Color32,
    raised: Color32,
    accent: Color32,
}

const PALETTES: [Palette; 4] = [
    // Water Lilies: cool blues and lilac, the calm pond at dusk.
    Palette {
        name: "睡莲",
        rail: Color32::from_rgb(0x07, 0x09, 0x0e),
        bg: Color32::from_rgb(0x0a, 0x0d, 0x13),
        card: Color32::from_rgb(0x10, 0x14, 0x1c),
        raised: Color32::from_rgb(0x19, 0x1e, 0x28),
        accent: Color32::from_rgb(0x9d, 0xb8, 0xd8),
    },
    // Impression Sunrise: warm orange over cool grey water.
    Palette {
        name: "日出",
        rail: Color32::from_rgb(0x0c, 0x0a, 0x0a),
        bg: Color32::from_rgb(0x12, 0x0f, 0x0e),
        card: Color32::from_rgb(0x1a, 0x16, 0x14),
        raised: Color32::from_rgb(0x24, 0x1e, 0x1b),
        accent: Color32::from_rgb(0xe8, 0x8b, 0x52),
    },
    // Wheat Field: gold and olive.
    Palette {
        name: "麦田",
        rail: Color32::from_rgb(0x0a, 0x0b, 0x08),
        bg: Color32::from_rgb(0x0f, 0x11, 0x0c),
        card: Color32::from_rgb(0x16, 0x19, 0x12),
        raised: Color32::from_rgb(0x1f, 0x23, 0x19),
        accent: Color32::from_rgb(0xd6, 0xbb, 0x63),
    },
    // Morning mist over the Seine: sage and pale green.
    Palette {
        name: "晨雾",
        rail: Color32::from_rgb(0x08, 0x0b, 0x0a),
        bg: Color32::from_rgb(0x0c, 0x10, 0x0f),
        card: Color32::from_rgb(0x12, 0x17, 0x16),
        raised: Color32::from_rgb(0x1b, 0x21, 0x1f),
        accent: Color32::from_rgb(0x86, 0xb8, 0xa4),
    },
];

fn theme() -> Palette {
    let idx = THEME.load(std::sync::atomic::Ordering::Relaxed);
    PALETTES[idx.min(PALETTES.len() - 1)]
}

fn bg() -> Color32 {
    theme().bg
}
fn card() -> Color32 {
    theme().card
}
fn raised() -> Color32 {
    theme().raised
}
fn rail_bg() -> Color32 {
    theme().rail
}
fn accent() -> Color32 {
    theme().accent
}

static THEME: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

const TEXT: Color32 = Color32::from_rgb(0xee, 0xf0, 0xf5);
const TEXT2: Color32 = Color32::from_rgb(0xa3, 0xa9, 0xb8);
const MUTED: Color32 = Color32::from_rgb(0x7a, 0x82, 0x96);
'''

rep(old_block, new_block, "palette table")

# 2) swap the constant uses for function calls
for name, fn in (
    ("BG", "bg()"),
    ("CARD", "card()"),
    ("RAISED", "raised()"),
    ("ACCENT", "accent()"),
):
    s = re.sub(rf"\b{name}\b(?!\s*:)", fn, s)
    print(f"ok   rewrite {name}")

# RAIL is only the panel background; RAY? keep it explicit
s = re.sub(r"\bRAIL\b(?!\s*:)", "rail_bg()", s)
print("ok   rewrite RAIL")

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
