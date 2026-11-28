//! Persisted defaults shared by the CLI, the daemon and the GUI.
//!
//! Stored as a tiny `key=value` file so any component can read or write it
//! without a schema, and the daemon can hot-reload changes made by the GUI.

use crate::device::Rgb;
use std::fs;
use std::path::PathBuf;

/// Zones the GUI exposes. The capability table can report more, but every board
/// this project has been tested on ships four, and the per-zone LED counts are
/// stored in that same order.
pub const ZONES: usize = 4;

fn candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(explicit) = std::env::var_os("AURA_CONFIG") {
        out.push(PathBuf::from(explicit));
    }
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
        let mut p = PathBuf::from(base);
        p.push("aura-rs");
        p.push("defaults.txt");
        out.push(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            out.push(dir.join("aura-rs.defaults.txt"));
        }
    }
    out.push(PathBuf::from("aura-rs.defaults.txt"));
    out
}

#[derive(Default, Clone, Debug)]
pub struct Defaults {
    pub zone: Option<usize>,
    pub leds: Option<usize>,
    /// Per-zone LED counts, comma separated in zone order. `leds` stays as the
    /// single-count fallback for configs written before zones diverged.
    pub zone_leds: Option<String>,
    /// Which frequency band each LED listens to, comma separated in LED order.
    /// Absent means the even low-to-high spread.
    pub band_map: Option<String>,
    pub anim: Option<String>,
    pub color: Option<String>,
    pub color2: Option<String>,
    pub saturation: Option<f32>,
    pub brightness: Option<f32>,
    pub speed: Option<f32>,
    pub theme: Option<usize>,
    pub fps: Option<u64>,
    pub lang: Option<u8>,
    /// "tray" or "close": the remembered answer to the close prompt.
    pub close_action: Option<String>,
    /// Per-LED overrides: `rrggbb` pins that LED, `-` lets the animation drive
    /// it. One slot per LED, in strip order.
    pub perled: Option<String>,
    /// Friendly name of the render endpoint to capture for music mode; empty
    /// means follow the system default.
    pub audio_device: Option<String>,
    /// Spectrum panel state: `bars|line,lo,hi,followRange`.
    pub spectrum: Option<String>,
    /// Folded rail groups, bit0 = effects, bit1 = music.
    pub rail_fold: Option<u8>,
    /// Aurora palette index.
    pub aurora: Option<u8>,
    /// Saved colour swatches, hex triplets separated by commas.
    pub presets: Option<String>,
}

impl Defaults {
    /// LED count per zone, in zone order.
    ///
    /// A zone the user never set comes back as `None` so the caller can fall
    /// back to the single `leds` value or to the firmware's own count.
    pub fn zone_leds(&self) -> [Option<usize>; ZONES] {
        let mut out = [None; ZONES];
        let Some(spec) = self.zone_leds.as_deref() else {
            return out;
        };
        for (i, part) in spec.split(',').take(ZONES).enumerate() {
            out[i] = part.trim().parse().ok().filter(|v| *v > 0);
        }
        out
    }

    pub fn color_rgb(&self) -> Option<Rgb> {
        self.color.as_deref().and_then(Rgb::parse)
    }

    pub fn color2_rgb(&self) -> Option<Rgb> {
        self.color2.as_deref().and_then(Rgb::parse)
    }
}

pub fn load() -> Defaults {
    let mut d = Defaults::default();
    for path in candidates() {
        let Ok(text) = fs::read_to_string(&path) else { continue };
        for line in text.lines() {
            let mut it = line.splitn(2, '=');
            let (Some(key), Some(val)) = (it.next(), it.next()) else { continue };
            let val = val.trim();
            match key.trim() {
                "zone" => d.zone = val.parse().ok(),
                "leds" => d.leds = val.parse().ok(),
                "zone_leds" => d.zone_leds = Some(val.to_string()),
                "band_map" => d.band_map = Some(val.to_string()),
                "anim" if !val.is_empty() => d.anim = Some(val.to_string()),
                "color" if !val.is_empty() => d.color = Some(val.to_string()),
                "color2" if !val.is_empty() => d.color2 = Some(val.to_string()),
                "saturation" => d.saturation = val.parse().ok(),
                "brightness" => d.brightness = val.parse().ok(),
                "speed" => d.speed = val.parse().ok(),
                "theme" => d.theme = val.parse().ok(),
                "fps" => d.fps = val.parse().ok(),
                "lang" => d.lang = val.parse().ok(),
                "close_action" if !val.is_empty() => d.close_action = Some(val.to_string()),
                "perled" if !val.is_empty() => d.perled = Some(val.to_string()),
                "audio_device" => d.audio_device = Some(val.to_string()),
                "spectrum" if !val.is_empty() => d.spectrum = Some(val.to_string()),
                "rail_fold" => d.rail_fold = val.parse().ok(),
                "aurora" => d.aurora = val.parse().ok(),
                "presets" => d.presets = Some(val.to_string()),
                _ => {}
            }
        }
        return d;
    }
    d
}

pub fn save(d: &Defaults) -> Result<PathBuf, String> {
    let text = format!(
        "zone={}\nleds={}\nanim={}\ncolor={}\ncolor2={}\nsaturation={}\nbrightness={}\nspeed={}\n",
        d.zone.map(|v| v.to_string()).unwrap_or_default(),
        d.leds.map(|v| v.to_string()).unwrap_or_default(),
        d.anim.clone().unwrap_or_default(),
        d.color.clone().unwrap_or_default(),
        d.color2.clone().unwrap_or_default(),
        d.saturation.map(|v| format!("{v:.2}")).unwrap_or_default(),
        d.brightness.map(|v| format!("{v:.2}")).unwrap_or_default(),
        d.speed.map(|v| format!("{v:.2}")).unwrap_or_default()
    );
    let text = format!(
        "{text}theme={}\nfps={}\nlang={}\nclose_action={}\nperled={}\naudio_device={}\nspectrum={}\nrail_fold={}\naurora={}\npresets={}\nzone_leds={}\nband_map={}\n",
        d.theme.map(|v| v.to_string()).unwrap_or_default(),
        d.fps.map(|v| v.to_string()).unwrap_or_default(),
        d.lang.map(|v| v.to_string()).unwrap_or_default(),
        d.close_action.clone().unwrap_or_default(),
        d.perled.clone().unwrap_or_default(),
        d.audio_device.clone().unwrap_or_default(),
        d.spectrum.clone().unwrap_or_default(),
        d.rail_fold.map(|v| v.to_string()).unwrap_or_default(),
        d.aurora.map(|v| v.to_string()).unwrap_or_default(),
        d.presets.clone().unwrap_or_default(),
        d.zone_leds.clone().unwrap_or_default(),
        d.band_map.clone().unwrap_or_default()
    );
    let mut last = String::from("no candidate path");
    for path in candidates() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        match fs::write(&path, &text) {
            Ok(()) => return Ok(path),
            Err(e) => last = format!("{}: {e}", path.display()),
        }
    }
    Err(format!("could not write defaults ({last})"))
}
