"""Four more presets, plus a debug hook to open the settings panel on launch."""

import sys

p = r"src\fx.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")


def rep(old, new, label):
    global s
    if old not in s:
        print(f"FAIL {label}")
        sys.exit(1)
    s = s.replace(old, new, 1)
    print(f"ok   {label}")


rep(
    "    /// Warm flicker.\n    Candle { color: Rgb },",
    """    /// Warm flicker.
    Candle { color: Rgb },
    /// Two colours growing from both ends toward the middle.
    Zipper { c1: Rgb, c2: Rgb, period: f32 },
    /// One bright dot circling the ring with a trail.
    Orbit { c1: Rgb, c2: Rgb, cycles_per_sec: f32, tail: usize },
    /// Alternating pair, breathing together.
    BreatheDual { c1: Rgb, c2: Rgb, period: f32 },
    /// Bar stacking up from the left in a two-colour gradient.
    Stack { c1: Rgb, c2: Rgb, period: f32 },""",
    "variants",
)

rep(
    '            "candle" | "flame" => Animation::Candle { color },',
    '''            "candle" | "flame" => Animation::Candle { color },
            "zipper" => Animation::Zipper {
                c1: color,
                c2: alt,
                period: 2.2,
            },
            "orbit" => Animation::Orbit {
                c1: color,
                c2: alt,
                cycles_per_sec: 0.18,
                tail: 5,
            },
            "breathedual" => Animation::BreatheDual {
                c1: color,
                c2: alt,
                period: 3.0,
            },
            "stack" => Animation::Stack {
                c1: color,
                c2: alt,
                period: 2.8,
            },''',
    "parse",
)

rep(
    '            ("candle", "烛光"),',
    '''            ("candle", "烛光"),
            ("zipper", "拉链"),
            ("orbit", "环绕"),
            ("breathe-dual", "双呼吸"),
            ("stack", "堆叠"),''',
    "names",
)

rep(
    """            Animation::Candle { color } => {""",
    """            Animation::Zipper { c1, c2, period } => {
                let ph = (t / period).fract();
                // Grow from both ends, hold, then release.
                let reach = if ph < 0.5 { ph * 2.0 } else { (1.0 - ph) * 2.0 };
                let edge = reach * (count as f32 / 2.0);
                (0..count)
                    .map(|i| {
                        let d = (i as f32).min((count - 1 - i) as f32);
                        if d < edge - 1.0 {
                            *c1
                        } else if d < edge {
                            mix(*c1, *c2, edge - d)
                        } else {
                            *c2
                        }
                    })
                    .collect()
            }
            Animation::Orbit {
                c1,
                c2,
                cycles_per_sec,
                tail,
            } => {
                let span = count as f32;
                let head = (t * cycles_per_sec).rem_euclid(1.0) * span;
                (0..count)
                    .map(|i| {
                        let d = ring_dist(i as f32, head, span);
                        if d < *tail as f32 {
                            let f = 1.0 - d / *tail as f32;
                            mix(*c1, *c2, d / *tail as f32).scale(f)
                        } else {
                            Rgb::new(0, 0, 0)
                        }
                    })
                    .collect()
            }
            Animation::BreatheDual { c1, c2, period } => {
                let lvl = 0.12 + 0.88 * ((t / period * std::f32::consts::TAU).sin() * 0.5 + 0.5);
                (0..count)
                    .map(|i| {
                        let c = if i % 2 == 0 { *c1 } else { *c2 };
                        c.scale(lvl)
                    })
                    .collect()
            }
            Animation::Stack { c1, c2, period } => {
                let ph = (t / period).fract();
                let filled = if ph < 0.7 { ph / 0.7 } else { 1.0 - (ph - 0.7) / 0.3 };
                let lit = (filled * count as f32).max(0.0);
                (0..count)
                    .map(|i| {
                        let d = lit - i as f32;
                        let f = if d >= 1.0 {
                            1.0
                        } else if d > 0.0 {
                            d
                        } else {
                            0.0
                        };
                        mix(*c1, *c2, i as f32 / count as f32).scale(f)
                    })
                    .collect()
            }
            Animation::Candle { color } => {""",
    "frame arms",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
