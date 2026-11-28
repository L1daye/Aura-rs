//! Music-reactive lighting: the analyser's output turned into LED frames.
//!
//! These are not time-only animations — every frame depends on what the machine
//! is playing right now, which is why they live apart from `fx`.

use crate::audio::{Snapshot, BANDS};
use crate::device::Rgb;

const MODES: [(&str, &str, &str); 10] = [
    ("music-level", "电平", "Level"),
    ("music-spectrum", "频谱", "Spectrum"),
    // Appended, never inserted: the id is what the config stores, so a new
    // mode has to leave the existing indices alone or every saved setting
    // switches to a different effect on upgrade.
    ("music-flow", "流动", "Flow"),
    ("music-wave", "波纹", "Wave"),
    ("music-split", "对撞", "Split"),
    ("music-mirror", "镜像", "Mirror"),
    ("music-comet", "彗星", "Comet"),
    ("music-breathe", "呼吸", "Breathe"),
    ("music-timbre", "音色", "Timbre"),
    ("music-rainbow", "彩虹", "Rainbow"),
];

pub fn names() -> &'static [(&'static str, &'static str, &'static str)] {
    &MODES
}

pub fn id(index: usize) -> &'static str {
    MODES.get(index).map(|m| m.0).unwrap_or(MODES[0].0)
}

pub fn index_of(id: &str) -> Option<usize> {
    if let Some(i) = MODES.iter().position(|m| m.0 == id) {
        return Some(i);
    }
    // Four modes were retired because they read as blinking rather than as
    // music. Configs written by an older build still name them, and a bare
    // `None` there leaves the strip black with no explanation, so each one
    // resolves to the mode that replaced it.
    let replacement = match id {
        "music-groove" => "music-flow",
        "music-pulse" => "music-wave",
        "music-bars" => "music-split",
        "music-strobe" => "music-timbre",
        _ => return None,
    };
    MODES.iter().position(|m| m.0 == replacement)
}

/// Even low-to-high spread: band that LED `i` of `n` listens to by default.
///
/// Band 0 is 40 Hz and the last band is 12 kHz, so this walks the log axis
/// from one end of the strip to the other.
pub fn default_band(i: usize, n: usize) -> usize {
    if n <= 1 {
        return 0;
    }
    (i * (BANDS - 1) / (n - 1)).min(BANDS - 1)
}

fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Rgb::new(f(a.r, b.r), f(a.g, b.g), f(a.b, b.b))
}

/// Interpolate in HSV instead of RGB.
///
/// A straight RGB lerp between orange and blue passes through grey, which is
/// why a mode that only mixes the two picks reads as washed out. Walking the
/// hue keeps the saturation the user actually chose.
fn lerp_hsv(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let (ha, sa, va) = a.to_hsv();
    let (mut hb, sb, vb) = b.to_hsv();
    // Short way round the wheel, or the mix sweeps through the far side.
    if hb - ha > 180.0 {
        hb -= 360.0;
    } else if ha - hb > 180.0 {
        hb += 360.0;
    }
    let t = t.clamp(0.0, 1.0);
    let h = (ha + (hb - ha) * t).rem_euclid(360.0);
    Rgb::from_hsv(h, sa + (sb - sa) * t, va + (vb - va) * t)
}

/// How the lights react to what is playing.
///
/// Loudness is always the base — it breathes with the mix. `kick` layers a
/// decaying pulse on top every time a transient is detected, so the two
/// combine instead of being an either/or choice. The two smoothings are
/// separate because they answer different questions: how still the brightness
/// should be, and how punchy a hit should feel.
#[derive(Clone, Copy)]
pub struct React {
    pub kick: bool,
    /// 0 = snappy, 1 = very calm.
    pub level_smooth: f32,
    /// 0 = sharp short hits, 1 = long soft swells.
    pub kick_smooth: f32,
}

impl Default for React {
    fn default() -> Self {
        React {
            kick: false,
            level_smooth: 0.35,
            kick_smooth: 0.35,
        }
    }
}

impl React {
    /// Band for LED `i` when the strip shows the whole spectrum.
    fn band_for(&self, i: usize, n: usize) -> usize {
        default_band(i, n)
    }

    fn level_tau(&self) -> f32 {
        0.03 + self.level_smooth.clamp(0.0, 1.0) * 0.45
    }

    /// How long one hit stays visible.
    fn kick_decay(&self) -> f32 {
        0.10 + self.kick_smooth.clamp(0.0, 1.0) * 0.35
    }

    /// Minimum gap between hits, so a busy passage cannot retrigger every frame.
    fn kick_gap(&self) -> f32 {
        // Always longer than the decay, so the pulse visibly falls back before
        // the next hit is allowed; otherwise it pins at full and just flickers.
        0.18 + self.kick_smooth.clamp(0.0, 1.0) * 0.35
    }
}

/// Envelope follower plus onset detector.
///
/// Onsets come from spectral flux over the whole spectrum rather than from one
/// fixed low band: the sum of positive frame-to-frame changes across all bands
/// rises sharply on any percussive attack and stays flat on sustained tones, so
/// a kick, a snare or a stab all register without hardcoding where they live.
/// The reference is a slow average of that flux, which is why quiet passages do
/// not fire and loud ones do not fire constantly.
#[derive(Clone, Copy)]
pub struct Smoother {
    level: f32,
    bands: [f32; BANDS],
    /// Last onset counter seen, so one hit fires once regardless of frame rate.
    last_seq: u64,
    pulse: f32,
    cooldown: f32,
}

impl Default for Smoother {
    fn default() -> Self {
        Smoother {
            level: 0.0,
            bands: [0.0; BANDS],
            last_seq: 0,
            pulse: 0.0,
            cooldown: 0.0,
        }
    }
}

impl Smoother {
    pub fn update(&mut self, snap: &Snapshot, dt: f32, react: React) {
        let k = 1.0 - (-dt / react.level_tau().max(0.005)).exp();
        let target_level = if snap.live { snap.level } else { 0.0 };
        self.level += (target_level - self.level) * k;

        for i in 0..BANDS {
            let raw = if snap.live { snap.bands[i] } else { 0.0 };
            self.bands[i] += (raw - self.bands[i]) * k;
        }

        // Onsets are detected on the capture thread at its own rate; the frame
        // here only reacts to the counter moving. Detecting in this loop would
        // see the same analysis window several times and either miss hits or
        // count one hit per frame.
        self.cooldown = (self.cooldown - dt).max(0.0);
        if snap.onset_seq != self.last_seq && snap.level > 0.03 {
            self.last_seq = snap.onset_seq;
            if react.kick && self.cooldown <= 0.0 {
                // Scale by how far the onset cleared the gate. Jumping every hit
                // to full brightness reads as a regular blink rather than as
                // the music; a hit just past the gate should barely show.
                let over = if snap.gate > 1e-4 { snap.odf / snap.gate } else { 1.0 };
                let t = ((over - 1.0) / 1.5).clamp(0.0, 1.0);
                self.pulse = 0.30 + 0.70 * t;
                self.cooldown = react.kick_gap();
            }
        }
        self.pulse *= (-dt / react.kick_decay().max(0.02)).exp();
    }

    /// What the lights actually use: the smoothed loudness, plus the hit pulse
    /// when the user asked for it.
    pub fn level_for(&self, react: React) -> f32 {
        if react.kick {
            (self.level + self.pulse * 0.55).min(1.0)
        } else {
            self.level
        }
    }

    /// Current hit strength, 0 when none is ringing.
    pub fn pulse(&self) -> f32 {
        self.pulse
    }


    fn band(&self, i: usize) -> f32 {
        self.bands[i.min(BANDS - 1)]
    }

    /// Where the energy sits across the spectrum: 0 = all bass, 1 = all top.
    ///
    /// A weighted mean of the bands, so it moves when the mix moves — a bass
    /// drop pulls it to the low end, a vocal or a hat pushes it up. Effects
    /// that travel use this instead of the clock, which is what makes them
    /// look like they are following the music rather than counting seconds.
    fn centroid(&self) -> f32 {
        let mut num = 0.0;
        let mut den = 0.0;
        for (i, &v) in self.bands.iter().enumerate() {
            num += v * i as f32;
            den += v;
        }
        if den > 1e-5 {
            ((num / den) / (BANDS - 1) as f32).clamp(0.0, 1.0)
        } else {
            // Silent: park it in the middle rather than snapping to one end.
            0.5
        }
    }

    /// Mean of the lowest `n` bands — the part a kick actually moves.
    ///
    /// Taking the mean rather than the peak matters: one noisy bin would
    /// otherwise pin the whole strip at full brightness.
    fn bass(&self, n: usize) -> f32 {
        let n = n.clamp(1, BANDS);
        self.bands[..n].iter().sum::<f32>() / n as f32
    }
}

/// Render one frame from the current analysis.
///
/// Every mode is a different *mapping* of the same numbers — how loud, which
/// band, where the energy sits, how hard the last hit was — so they stay
/// distinguishable at a glance instead of being recolours of each other.
pub fn render(
    mode: usize,
    t: f32,
    smooth: &Smoother,
    live: bool,
    // Which band each LED listens to. Empty means the even low-to-high spread;
    // entries past the end or out of range fall back to it, so changing the
    // LED count can never leave a hole.
    map: &[usize],
    // Kept in the signature for the call sites even though no mode flashes on
    // a beat any more: a per-frame on/off was exactly what read as blinking.
    _beat: bool,
    colors: [Rgb; 2],
    n: usize,
    react: React,
) -> Vec<Rgb> {
    let n = n.max(1);
    let [c1, c2] = colors;
    let level = smooth.level_for(react);
    // Position along the strip, 0 at the first LED and 1 at the last.
    let spread = |i: usize| i as f32 / (n - 1).max(1) as f32;
    let band_of = |i: usize| {
        map.get(i)
            .copied()
            .filter(|b| *b < BANDS)
            .unwrap_or_else(|| react.band_for(i, n))
    };
    // Energy under LED `i` when the whole spectrum is spread across the strip.
    let band = |i: usize| {
        if live {
            smooth.band(band_of(i))
        } else {
            0.0
        }
    };

    (0..n)
        .map(|i| match mode {
            // 电平: the whole strip breathes with the loudness, in the primary
            // colour.
            0 => c1.scale(level),
            // 频谱: one band per LED across the spectrum; colour walks c1 -> c2.
            1 => lerp(c1, c2, spread(i)).scale(band(i)),
            // 流动: a gradient scrolling along the strip, its speed following
            // the loudness. Distinct from 呼吸 by moving at all, and from
            // 彩虹 by being one bright band travelling instead of a hue sweep.
            2 => {
                let u = (spread(i) + t * (0.15 + 0.85 * level)).rem_euclid(1.0);
                let swell = 0.5 + 0.5 * (u * core::f32::consts::TAU).cos();
                lerp(c1, c2, u).scale((0.25 + 0.75 * swell) * level)
            }
            // 波纹: a travelling sine. The wavelength shortens as the mix gets
            // louder, so the bands visibly tighten on a chorus and open up
            // again when it drops.
            3 => {
                // Capped at three crests: an eight-LED strip sampled finer
                // than that aliases into a shimmer instead of a wave.
                let crests = 1.0 + 2.0 * level;
                let phase = spread(i) * core::f32::consts::TAU * crests - t * 2.2;
                let v = (0.5 + 0.5 * phase.sin()) * level;
                lerp(c1, c2, spread(i)).scale(v)
            }
            // 对撞: the two picks come in from opposite ends and meet in the
            // middle; how far they reach is the loudness, so a drop closes the
            // gap and silence leaves two dark stubs.
            4 => {
                let reach = (0.15 + 0.85 * level).clamp(0.0, 1.0) * 0.5;
                let d = spread(i);
                let lit = if d < reach {
                    1.0 - d / reach
                } else if 1.0 - d < reach {
                    1.0 - (1.0 - d) / reach
                } else {
                    0.0
                };
                lerp(c1, c2, d).scale((lit * level).clamp(0.0, 1.0))
            }
            // 镜像: the spectrum runs outward from the centre, so the bass
            // lands in the middle and the strip reads as symmetric.
            5 => {
                let centre = (n - 1) as f32 / 2.0;
                let d = ((i as f32 - centre).abs() / centre.max(1.0)).clamp(0.0, 1.0);
                let b = (d * (BANDS - 1) as f32).round() as usize;
                let v = if live { smooth.band(b) } else { 0.0 };
                lerp(c1, c2, d).scale(v)
            }
            // 彗星: the spectral centroid decides *where* the light sits and
            // the loudness how bright the tail is, so it follows a bass drop
            // and a vocal line to different places.
            6 => {
                let head = smooth.centroid() * (n - 1) as f32;
                let lag = (i as f32 - head).abs() / (n as f32 * 0.30).max(1.0);
                // The floor keeps the tail visible on a quiet passage; without
                // it the comet is a single lit LED that blinks as the centroid
                // jumps, which reads as a fault rather than as an effect. It is
                // gated on there being signal at all, or the strip stays lit
                // after the music stops.
                let playing = if live && level > 0.03 { 1.0 } else { 0.0 };
                let v =
                    ((-lag * lag * 2.0).exp() * (0.30 + 0.70 * level) * playing).clamp(0.0, 1.0);
                lerp(c1, c2, lag.clamp(0.0, 1.0)).scale(v)
            }
            // 呼吸: a slow swell driven by the low end, the two picks crossing
            // into each other. The calm one, for background music.
            7 => {
                let bass = if live { smooth.bass(16) } else { 0.0 };
                let phase = 0.5 + 0.5 * (t * 0.9).sin();
                // The floor keeps a quiet passage visible, but it may only
                // apply while something is actually playing: the loopback has
                // a noise floor of its own, and a bare floor would leave the
                // strip glowing after the music stops.
                let playing = if live && level > 0.03 { 1.0 } else { 0.0 };
                let v = ((0.15 + 0.85 * bass) * (0.6 + 0.4 * phase) * playing).clamp(0.0, 1.0);
                lerp(c1, c2, phase).scale(v)
            }
            // 音色: the whole strip takes one colour, and that colour is the
            // spectral centroid — bass pulls it towards the primary pick, hats
            // push it to the secondary. Brightness stays on the loudness, so
            // it is the most legible mode on a short strip.
            8 => {
                let tone = smooth.centroid();
                lerp_hsv(c1, c2, tone).scale(level.powf(0.8))
            }
            // 彩虹: hue across the strip, height from the band, and a slow
            // drift so a sustained chord does not freeze.
            9 => {
                let hue = (spread(i) * 300.0 + t * 25.0 + level * 90.0) % 360.0;
                // Bands are gated by the overall level, so used raw they leave
                // the strip at a tenth of full brightness; the power curve
                // lifts the quiet bands without clipping the loud ones.
                Rgb::from_hsv(hue, 0.85, 1.0).scale(band(i).powf(0.6))
            }
            // Anything out of range collapses to the plain level, so a stale
            // index can never leave the strip black.
            _ => c1.scale(level),
        })
        .collect()
}
