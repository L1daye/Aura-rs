"""Two-colour animations: dual / collide / wave / aurora / comet / gradient."""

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


# --- variants --------------------------------------------------------------
rep(
    "    Comet { cycles_per_sec: f32 },",
    "    Comet { c1: Rgb, c2: Rgb, cycles_per_sec: f32 },",
    "Comet variant",
)
rep(
    "    /// Two hues locked 180 degrees apart, alternating per LED.\n    Dual { cycles_per_sec: f32 },",
    "    /// Two colours alternating per LED.\n    Dual { c1: Rgb, c2: Rgb, cycles_per_sec: f32 },",
    "Dual variant",
)
rep(
    "    /// Two comets running at each other from both ends.\n    Collide { cycles_per_sec: f32, tail: usize },",
    "    /// Two comets running at each other from both ends.\n    Collide { c1: Rgb, c2: Rgb, cycles_per_sec: f32, tail: usize },",
    "Collide variant",
)
rep(
    "    /// Colour gradient across the strip that breathes in brightness.\n    BreatheGradient { color: Rgb, period: f32 },",
    "    /// Colour gradient across the strip that breathes in brightness.\n    BreatheGradient { c1: Rgb, c2: Rgb, period: f32 },",
    "BreatheGradient variant",
)
rep(
    "    /// Travelling sine, hue shifting along the strip.\n    Wave { color: Rgb },",
    "    /// Travelling sine, hue shifting along the strip.\n    Wave { c1: Rgb, c2: Rgb },",
    "Wave variant",
)
rep(
    "    /// Slow multi-hue drift at low saturation.\n    Aurora { color: Rgb },",
    "    /// Slow multi-hue drift at low saturation.\n    Aurora { c1: Rgb, c2: Rgb },",
    "Aurora variant",
)

# --- parse: add an alternate colour ---------------------------------------
rep(
    "    pub fn parse(name: &str, color: Rgb) -> Option<Animation> {",
    """    /// Parse with a single colour; two-colour animations get a complement.
    pub fn parse(name: &str, color: Rgb) -> Option<Animation> {
        let (h, s, v) = color.to_hsv();
        let complement = Rgb::from_hsv(h + 180.0, s.max(0.55), v.max(0.55));
        Animation::parse2(name, color, complement)
    }

    /// Parse with both colours. `c2` is only used by the two-colour effects.
    pub fn parse2(name: &str, color: Rgb, alt: Rgb) -> Option<Animation> {""",
    "parse2",
)

rep(
    '            "comet" => Animation::Comet {\n                cycles_per_sec: 0.3,\n            },',
    '            "comet" => Animation::Comet {\n                c1: color,\n                c2: alt,\n                cycles_per_sec: 0.3,\n            },',
    "parse comet",
)
rep(
    '            "collide" => Animation::Collide {\n                cycles_per_sec: 0.35,\n                tail: 4,\n            },',
    '            "collide" => Animation::Collide {\n                c1: color,\n                c2: alt,\n                cycles_per_sec: 0.35,\n                tail: 4,\n            },',
    "parse collide",
)
rep(
    '            "dual" => Animation::Dual {\n                cycles_per_sec: 0.15,\n            },',
    '            "dual" => Animation::Dual {\n                c1: color,\n                c2: alt,\n                cycles_per_sec: 0.15,\n            },',
    "parse dual",
)
rep(
    '            "breathegradient" | "gradient" => Animation::BreatheGradient { color, period: 4.0 },',
    '            "breathegradient" | "gradient" => Animation::BreatheGradient {\n                c1: color,\n                c2: alt,\n                period: 4.0,\n            },',
    "parse gradient",
)
rep('            "wave" | "seawave" => Animation::Wave { color },', '            "wave" | "seawave" => Animation::Wave { c1: color, c2: alt },', "parse wave")
rep('            "aurora" => Animation::Aurora { color },', '            "aurora" => Animation::Aurora { c1: color, c2: alt },', "parse aurora")

# --- frame arms -----------------------------------------------------------
rep(
    """            Animation::Comet { cycles_per_sec } => {""",
    """            Animation::Comet { c1, c2, cycles_per_sec } => {""",
    "comet arm head",
)
rep(
    """                        let hue = (i as f32 / count as f32) * 360.0;
                        Rgb::from_hsv(hue, 1.0, lvl)""",
    """                        let mixed = mix(*c1, *c2, i as f32 / count as f32);
                        mixed.scale(lvl)""",
    "comet arm body",
)
rep(
    """            Animation::Collide {
                cycles_per_sec,
                tail,
            } => {""",
    """            Animation::Collide {
                c1,
                c2,
                cycles_per_sec,
                tail,
            } => {""",
    "collide arm head",
)
rep(
    """                        let c1 = Rgb::from_hsv(200.0, 1.0, l);
                        let c2 = Rgb::from_hsv(0.0, 1.0, r);
                        Rgb::new(
                            c1.r.saturating_add(c2.r),
                            c1.g.saturating_add(c2.g),
                            c1.b.saturating_add(c2.b),
                        )""",
    """                        let a = c1.scale(l);
                        let b = c2.scale(r);
                        Rgb::new(
                            a.r.saturating_add(b.r),
                            a.g.saturating_add(b.g),
                            a.b.saturating_add(b.b),
                        )""",
    "collide arm body",
)
rep(
    """            Animation::Dual { cycles_per_sec } => {
                let base = t * cycles_per_sec * 360.0;
                (0..count)
                    .map(|i| {
                        if i % 2 == 0 {
                            Rgb::from_hsv(base, 1.0, 1.0)
                        } else {
                            Rgb::from_hsv(base + 180.0, 1.0, 1.0)
                        }
                    })
                    .collect()
            }""",
    """            Animation::Dual { c1, c2, cycles_per_sec } => {
                // Both colours chase their own hue so the pair travels together.
                let (h1, s1, v1) = c1.to_hsv();
                let (h2, s2, v2) = c2.to_hsv();
                let shift = t * cycles_per_sec * 360.0;
                (0..count)
                    .map(|i| {
                        if i % 2 == 0 {
                            Rgb::from_hsv(h1 + shift, s1, v1)
                        } else {
                            Rgb::from_hsv(h2 + shift, s2, v2)
                        }
                    })
                    .collect()
            }""",
    "dual arm",
)
rep(
    """            Animation::BreatheGradient { color, period } => {
                let (base, _, _) = color.to_hsv();
                let lvl = 0.12 + 0.88 * ((t / period * std::f32::consts::TAU).sin() * 0.5 + 0.5);
                (0..count)
                    .map(|i| {
                        let hue = base + 70.0 * (i as f32 / count as f32);
                        Rgb::from_hsv(hue, 1.0, lvl)
                    })
                    .collect()
            }""",
    """            Animation::BreatheGradient { c1, c2, period } => {
                let lvl = 0.12 + 0.88 * ((t / period * std::f32::consts::TAU).sin() * 0.5 + 0.5);
                (0..count)
                    .map(|i| mix(*c1, *c2, i as f32 / count as f32).scale(lvl))
                    .collect()
            }""",
    "gradient arm",
)
rep(
    """            Animation::Wave { color } => {
                let (base, _, _) = color.to_hsv();
                (0..count)
                    .map(|i| {
                        let ph = t * 2.0 - i as f32 * 0.85;
                        let s = ph.sin() * 0.5 + 0.5;
                        Rgb::from_hsv(base + 45.0 * s, 1.0, 0.2 + 0.8 * s)
                    })
                    .collect()
            }""",
    """            Animation::Wave { c1, c2 } => {
                (0..count)
                    .map(|i| {
                        let ph = t * 2.0 - i as f32 * 0.85;
                        let s = ph.sin() * 0.5 + 0.5;
                        mix(*c1, *c2, s).scale(0.2 + 0.8 * s)
                    })
                    .collect()
            }""",
    "wave arm",
)
rep(
    """            Animation::Aurora { color } => {
                let (base, _, _) = color.to_hsv();
                (0..count)
                    .map(|i| {
                        let x = i as f32 / count as f32;
                        let hue = base + 140.0 * x + t * 18.0;
                        let v = 0.42 + 0.38 * (t * 0.9 + x * 6.0).sin();
                        let s = 0.55 + 0.25 * (t * 0.5 + x * 3.0).cos();
                        Rgb::from_hsv(hue, s.clamp(0.0, 1.0), v.clamp(0.0, 1.0))
                    })
                    .collect()
            }""",
    """            Animation::Aurora { c1, c2 } => {
                let (h1, s1, v1) = c1.to_hsv();
                let (h2, s2, v2) = c2.to_hsv();
                (0..count)
                    .map(|i| {
                        let x = i as f32 / count as f32;
                        // Hue travels from c1 toward c2, with a slow drift.
                        let mut h = h1 + (h2 - h1) * x + t * 18.0;
                        if (h2 - h1).abs() > 180.0 {
                            h = h1 - (360.0 - (h2 - h1).abs()) * x + t * 18.0;
                        }
                        let v = (0.42 + 0.38 * (t * 0.9 + x * 6.0).sin()) * v1.max(v2);
                        let s = (0.55 + 0.25 * (t * 0.5 + x * 3.0).cos())
                            * ((s1 + s2) * 0.5).max(0.4);
                        Rgb::from_hsv(h, s.clamp(0.0, 1.0), v.clamp(0.0, 1.0))
                    })
                    .collect()
            }""",
    "aurora arm",
)

# --- mix helper -----------------------------------------------------------
rep(
    "/// Distance between two positions on a ring",
    """/// Linear blend between two colours in RGB space.
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Rgb::new(lerp(a.r, b.r), lerp(a.g, b.g), lerp(a.b, b.b))
}

/// Distance between two positions on a ring""",
    "mix helper",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
