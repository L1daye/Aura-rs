//! Software effect engine.
//!
//! The vendor keeps most effects inside the controller firmware (see
//! `crate::proto::Effect`), but it also streams per-LED frames in direct mode.
//! These generators reproduce that layer: given a timestamp they produce the
//! exact LED buffer to push, so the GUI preview and the strip always agree.

use crate::device::Rgb;

#[derive(Debug, Clone)]
pub enum Animation {
    Off,
    Static(Rgb),
    Breathing { color: Rgb, period: f32 },
    Rainbow { cycles_per_sec: f32, spread: f32 },
    SpectrumCycle { cycles_per_sec: f32 },
    Chase { color: Rgb, speed: f32, tail: usize },
    Comet { c1: Rgb, c2: Rgb, cycles_per_sec: f32 },
    Pulse { color: Rgb, period: f32, tail: usize },
    /// Ping-pong comet — reads far busier than a one-way chase on short strips.
    Bounce { color: Rgb, cycles_per_sec: f32, tail: usize },
    /// Two comets running at each other from both ends.
    Collide { c1: Rgb, c2: Rgb, cycles_per_sec: f32, tail: usize },
    /// Two colours alternating per LED.
    Dual { c1: Rgb, c2: Rgb, cycles_per_sec: f32 },
    /// Colour gradient across the strip that breathes in brightness.
    BreatheGradient { c1: Rgb, c2: Rgb, period: f32 },
    /// Travelling sine, hue shifting along the strip.
    Wave { c1: Rgb, c2: Rgb },
    /// Slow multi-hue drift at low saturation.
    Aurora { c1: Rgb, c2: Rgb },
    /// Deterministic sparkles over a dim base.
    Sparkle { color: Rgb },
    /// Narrow band sweeping with a soft falloff.
    Radar { color: Rgb, cycles_per_sec: f32 },
    /// Double thump.
    Heartbeat { color: Rgb },
    /// Bar that fills then drops, like a level meter.
    Meter { color: Rgb, period: f32 },
    /// Warm flicker.
    Candle { color: Rgb },
    /// Two colours growing from both ends toward the middle.
    Zipper { c1: Rgb, c2: Rgb, period: f32 },
    /// One bright dot circling the ring with a trail.
    Orbit { c1: Rgb, c2: Rgb, cycles_per_sec: f32, tail: usize },
    /// Alternating pair, breathing together.
    BreatheDual { c1: Rgb, c2: Rgb, period: f32 },
    /// Bar stacking up from the left in a two-colour gradient.
    Stack { c1: Rgb, c2: Rgb, period: f32 },
}

/// Cheap deterministic hash: the sparkle and flicker patterns are reproducible
/// from a timestamp, so no random source or stored state is needed.
fn hash(a: u32, b: u32) -> u32 {
    let mut x = a
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(b.wrapping_mul(0x85EB_CA6B));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2545_F491);
    x ^= x >> 13;
    x
}

/// Global modifiers applied after an animation produces its frame.
#[derive(Clone, Copy, Debug)]
pub struct Mods {
    pub saturation: f32,
    pub brightness: f32,
    pub speed: f32,
}

impl Default for Mods {
    fn default() -> Self {
        Mods {
            saturation: 1.0,
            brightness: 1.0,
            speed: 1.0,
        }
    }
}

/// Linear blend between two colours in RGB space.
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Rgb::new(lerp(a.r, b.r), lerp(a.g, b.g), lerp(a.b, b.b))
}

/// Distance between two positions on a ring of `n` steps, so a pattern that
/// runs off one end continues into the other instead of jumping.
fn ring_dist(a: f32, b: f32, n: f32) -> f32 {
    let d = (a - b).abs();
    d.min((n - d).abs())
}

impl Animation {
    /// Parse with a single colour; two-colour animations get a complement.
    pub fn parse(name: &str, color: Rgb) -> Option<Animation> {
        let (h, s, v) = color.to_hsv();
        let complement = Rgb::from_hsv(h + 180.0, s.max(0.55), v.max(0.55));
        Animation::parse2(name, color, complement)
    }

    /// Parse with both colours. `c2` is only used by the two-colour effects.
    pub fn parse2(name: &str, color: Rgb, alt: Rgb) -> Option<Animation> {
        let n = name.to_ascii_lowercase().replace(['-', '_', ' '], "");
        Some(match n.as_str() {
            "off" => Animation::Off,
            "static" => Animation::Static(color),
            "breathing" | "breath" => Animation::Breathing { color, period: 3.0 },
            "rainbow" => Animation::Rainbow {
                cycles_per_sec: 0.1,
                spread: 360.0,
            },
            "spectrumcycle" | "colorcycle" => Animation::SpectrumCycle {
                cycles_per_sec: 0.1,
            },
            "chase" => Animation::Chase {
                color,
                speed: 12.0,
                tail: 4,
            },
            "comet" => Animation::Comet {
                c1: color,
                c2: alt,
                cycles_per_sec: 0.3,
            },
            "pulse" => Animation::Pulse {
                color,
                period: 1.6,
                tail: 6,
            },
            "bounce" => Animation::Bounce {
                color,
                cycles_per_sec: 0.4,
                tail: 4,
            },
            "collide" => Animation::Collide {
                c1: color,
                c2: alt,
                cycles_per_sec: 0.35,
                tail: 4,
            },
            "dual" => Animation::Dual {
                c1: color,
                c2: alt,
                cycles_per_sec: 0.15,
            },
            "breathegradient" | "gradient" => Animation::BreatheGradient {
                c1: color,
                c2: alt,
                period: 4.0,
            },
            "wave" | "seawave" => Animation::Wave { c1: color, c2: alt },
            "aurora" => Animation::Aurora { c1: color, c2: alt },
            "sparkle" | "stars" => Animation::Sparkle { color },
            "radar" | "scan" => Animation::Radar {
                color,
                cycles_per_sec: 0.45,
            },
            "heartbeat" => Animation::Heartbeat { color },
            "meter" | "vu" => Animation::Meter {
                color,
                period: 2.4,
            },
            "candle" | "flame" => Animation::Candle { color },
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
            },
            _ => return None,
        })
    }

    /// Names understood by `parse`, in the order the UI lists them.
    pub fn names() -> &'static [(&'static str, &'static str, &'static str)] {
        &[
            ("static", "常量", "Static"),
            ("breathing", "呼吸", "Breathing"),
            ("pulse", "脉冲", "Pulse"),
            ("heartbeat", "心跳", "Heartbeat"),
            ("breathe-gradient", "渐变呼吸", "Fade gradient"),
            ("candle", "烛光", "Candle"),
            ("zipper", "拉链", "Zipper"),
            ("orbit", "环绕", "Orbit"),
            ("breathe-dual", "双呼吸", "Dual breathing"),
            ("stack", "堆叠", "Stack"),
            ("chase", "追逐", "Chase"),
            ("bounce", "弹跳", "Bounce"),
            ("radar", "扫描", "Sweep"),
            ("meter", "电平", "Level meter"),
            ("collide", "对冲", "Collide"),
            ("dual", "双色", "Two-tone"),
            ("comet", "彗星", "Comet"),
            ("sparkle", "星火", "Sparkle"),
            ("wave", "海浪", "Wave"),
            ("aurora", "极光", "Aurora"),
            ("rainbow", "色环", "Colour ring"),
            ("spectrum-cycle", "色轮", "Spectrum cycle"),
            ("off", "熄灭", "Off"),
        ]
    }

    /// Render one frame with the global modifiers applied. Speed scales time,
    /// saturation and brightness post-process every LED.
    pub fn render(&self, t: f32, n: usize, m: Mods) -> Vec<Rgb> {
        let frame = self.frame(t * m.speed, n);
        let sat_identity = (m.saturation - 1.0).abs() < 0.001;
        let val_identity = (m.brightness - 1.0).abs() < 0.001;
        if sat_identity && val_identity {
            return frame;
        }
        frame
            .iter()
            .map(|c| {
                let (h, s, v) = c.to_hsv();
                Rgb::from_hsv(
                    h,
                    if sat_identity { s } else { (s * m.saturation).clamp(0.0, 1.0) },
                    if val_identity { v } else { (v * m.brightness).clamp(0.0, 1.0) },
                )
            })
            .collect()
    }

    /// Render one frame of `n` LEDs at time `t` (seconds since start).
    pub fn frame(&self, t: f32, n: usize) -> Vec<Rgb> {
        let count = n.max(1);
        match self {
            Animation::Off => vec![Rgb::new(0, 0, 0); count],
            Animation::Static(c) => vec![*c; count],
            Animation::Breathing { color, period } => {
                let phase = (t / period * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                let level = 0.15 + 0.85 * phase;
                vec![color.scale(level); count]
            }
            Animation::Rainbow {
                cycles_per_sec,
                spread,
            } => (0..count)
                .map(|i| {
                    let base = t * cycles_per_sec * 360.0;
                    let hue = base + (i as f32 / count as f32) * spread;
                    Rgb::from_hsv(hue, 1.0, 1.0)
                })
                .collect(),
            Animation::SpectrumCycle { cycles_per_sec } => {
                let hue = t * cycles_per_sec * 360.0;
                vec![Rgb::from_hsv(hue, 1.0, 1.0); count]
            }
            Animation::Chase { color, speed, tail } => {
                let span = count as f32;
                let head = (t * speed).rem_euclid(span);
                (0..count)
                    .map(|i| {
                        let d = ring_dist(i as f32, head, span);
                        if d < *tail as f32 {
                            color.scale(1.0 - d / *tail as f32)
                        } else {
                            Rgb::new(0, 0, 0)
                        }
                    })
                    .collect()
            }
            Animation::Comet { c1, c2, cycles_per_sec } => {
                // The head has to be fractional. Moving it in whole-LED steps
                // makes the comet jump one LED every cycle/count seconds, which
                // reads as stutter however smooth the frame rate is.
                let span = count as f32;
                let head = (t * cycles_per_sec).rem_euclid(1.0) * span;
                let tail = 6.0f32.min(span);
                (0..count)
                    .map(|i| {
                        let d = ring_dist(i as f32, head, span);
                        let lvl = (1.0 - d / tail).max(0.0);
                        let mixed = mix(*c1, *c2, i as f32 / count as f32);
                        mixed.scale(lvl)
                    })
                    .collect()
            }
            Animation::Pulse { color, period, tail } => {
                // Run the pulse from off one end to off the other. Wrapping the
                // path at the strip edge made it vanish mid-air and pop back at
                // full brightness, which is the hard seam at the loop point.
                let span = (count + 2 * tail) as f32;
                let pos = (t / period).fract() * span - *tail as f32;
                (0..count)
                    .map(|i| {
                        let d = (pos - i as f32).abs();
                        let lvl = (1.0 - d / *tail as f32).max(0.0);
                        color.scale(lvl)
                    })
                    .collect()
            }
            Animation::Bounce {
                color,
                cycles_per_sec,
                tail,
            } => {
                let span = (count.max(2) - 1) as f32;
                let phase = (t * cycles_per_sec * 2.0).rem_euclid(2.0);
                let head = if phase <= 1.0 {
                    phase * span
                } else {
                    (2.0 - phase) * span
                };
                (0..count)
                    .map(|i| {
                        let d = (head - i as f32).abs();
                        if d < *tail as f32 {
                            color.scale(1.0 - d / *tail as f32)
                        } else {
                            Rgb::new(0, 0, 0)
                        }
                    })
                    .collect()
            }
            Animation::Collide {
                c1,
                c2,
                cycles_per_sec,
                tail,
            } => {
                let span = (count.max(2) - 1) as f32;
                let pos = (t * cycles_per_sec).rem_euclid(1.0) * span;
                let left = pos;
                let right = span - pos;
                (0..count)
                    .map(|i| {
                        let x = i as f32;
                        let dl = (x - left).abs();
                        let dr = (x - right).abs();
                        let l = if dl < *tail as f32 {
                            1.0 - dl / *tail as f32
                        } else {
                            0.0
                        };
                        let r = if dr < *tail as f32 {
                            1.0 - dr / *tail as f32
                        } else {
                            0.0
                        };
                        let a = c1.scale(l);
                        let b = c2.scale(r);
                        Rgb::new(
                            a.r.saturating_add(b.r),
                            a.g.saturating_add(b.g),
                            a.b.saturating_add(b.b),
                        )
                    })
                    .collect()
            }
            Animation::Dual { c1, c2, cycles_per_sec } => {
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
            }
            Animation::BreatheGradient { c1, c2, period } => {
                let lvl = 0.12 + 0.88 * ((t / period * std::f32::consts::TAU).sin() * 0.5 + 0.5);
                (0..count)
                    .map(|i| mix(*c1, *c2, i as f32 / count as f32).scale(lvl))
                    .collect()
            }
            Animation::Wave { c1, c2 } => {
                (0..count)
                    .map(|i| {
                        let ph = t * 2.0 - i as f32 * 0.85;
                        let s = ph.sin() * 0.5 + 0.5;
                        mix(*c1, *c2, s).scale(0.2 + 0.8 * s)
                    })
                    .collect()
            }
            Animation::Aurora { c1, c2 } => {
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
            }
            Animation::Sparkle { color } => {
                let tick = (t * 9.0) as u32;
                let dim = color.scale(0.05);
                (0..count)
                    .map(|i| {
                        let h = hash(i as u32, tick);
                        if h % 4 == 0 {
                            color.scale(0.5 + 0.5 * ((h >> 9) % 100) as f32 / 100.0)
                        } else {
                            dim
                        }
                    })
                    .collect()
            }
            Animation::Radar {
                color,
                cycles_per_sec,
            } => {
                let span = count as f32;
                let pos = (t * cycles_per_sec).rem_euclid(1.0) * span;
                (0..count)
                    .map(|i| {
                        let d = ring_dist(i as f32, pos, span);
                        color.scale((-(d * d) / 1.8).exp())
                    })
                    .collect()
            }
            Animation::Heartbeat { color } => {
                let p = (t / 1.1).fract();
                let bump = |c: f32, w: f32| {
                    let d = p - c;
                    (-(d * d) / (2.0 * w * w)).exp()
                };
                let e = bump(0.10, 0.045) + 0.65 * bump(0.30, 0.045);
                let lvl = (0.05 + e).clamp(0.05, 1.0);
                vec![color.scale(lvl); count]
            }
            Animation::Meter { color, period } => {
                // Fill 0 -> n over the first half, then drain n -> 0, so the
                // bar empties from the far end instead of snapping back.
                let ph = (t / period).fract();
                let level = if ph < 0.5 {
                    ph * 2.0
                } else {
                    1.0 - (ph - 0.5) * 2.0
                };
                let lit = level * count as f32;
                (0..count)
                    .map(|i| {
                        let d = lit - i as f32;
                        if d >= 1.0 {
                            *color
                        } else if d > 0.0 {
                            color.scale(d)
                        } else {
                            Rgb::new(0, 0, 0)
                        }
                    })
                    .collect()
            }
            Animation::Zipper { c1, c2, period } => {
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
            Animation::Candle { color } => {
                let (base, _, _) = color.to_hsv();
                (0..count)
                    .map(|i| {
                        let h = hash(i as u32, (t * 11.0) as u32);
                        let f = 0.55 + 0.45 * (h % 1000) as f32 / 1000.0;
                        let jitter = 6.0 * ((h >> 10) % 100) as f32 / 100.0;
                        Rgb::from_hsv(base + jitter, 0.9, f.clamp(0.0, 1.0))
                    })
                    .collect()
            }
        }
    }
}