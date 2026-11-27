//! Music-reactive lighting: the analyser's output turned into LED frames.
//!
//! These are not time-only animations — every frame depends on what the machine
//! is playing right now, which is why they live apart from `fx`.

use crate::audio::{Snapshot, BANDS};
use crate::device::Rgb;

const MODES: [(&str, &str, &str); 4] = [
    ("music-level", "电平", "Level"),
    ("music-spectrum", "频谱", "Spectrum"),
    ("music-pulse", "脉冲", "Pulse"),
    ("music-groove", "律动", "Groove"),
];

pub fn names() -> &'static [(&'static str, &'static str, &'static str)] {
    &MODES
}

pub fn id(index: usize) -> &'static str {
    MODES.get(index).map(|m| m.0).unwrap_or(MODES[0].0)
}

pub fn index_of(id: &str) -> Option<usize> {
    MODES.iter().position(|m| m.0 == id)
}

fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Rgb::new(f(a.r, b.r), f(a.g, b.g), f(a.b, b.b))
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
        if n <= 1 {
            return 0;
        }
        i * (BANDS - 1) / (n - 1)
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
}

/// Render one frame from the current analysis.
pub fn render(
    mode: usize,
    t: f32,
    smooth: &Smoother,
    live: bool,
    beat: bool,
    colors: [Rgb; 2],
    n: usize,
    react: React,
) -> Vec<Rgb> {
    let n = n.max(1);
    let [c1, c2] = colors;
    let level = smooth.level_for(react);

    (0..n)
        .map(|i| match mode {
            // The whole strip breathes with the loudness, in the primary colour.
            0 => c1.scale(level),
            // One band per LED across the spectrum; colour walks c1 -> c2.
            1 => {
                let band = react.band_for(i, n);
                let v = if live { smooth.band(band) } else { 0.0 };
                lerp(c1, c2, i as f32 / (n - 1).max(1) as f32).scale(v)
            }
            // Bass pushes a crest out from the middle, so hits travel outward.
            2 => {
                let bass = if live { smooth.band(0) } else { 0.0 };
                let centre = (n - 1) as f32 / 2.0;
                let dist = (i as f32 - centre).abs() / centre.max(1.0);
                let travel = (t * 1.6).fract();
                let ring = (1.0 - (dist - travel).abs() * 3.2).max(0.0);
                let v = (bass * 0.55 + ring * level * 0.9).clamp(0.0, 1.0);
                lerp(c1, c2, dist).scale(v)
            }
            // Level drives a hue walk; a detected beat flashes everything.
            _ => {
                let hue = t * 40.0 + level * 260.0;
                let base = Rgb::from_hsv(hue % 360.0, 0.75, 1.0);
                let flash = if beat { 1.0 } else { 0.35 };
                let v = (level * 0.85 + flash * level).clamp(0.0, 1.0);
                lerp(c1, base, 0.65).scale(v)
            }
        })
        .collect()
}
