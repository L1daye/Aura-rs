"""Stage 2a: global saturation / brightness / speed modifiers plus a zone
selector in the config."""

import re
import sys


def patch(path, edits):
    s = open(path, encoding="utf-8", newline="").read().replace("\r\n", "\n")
    for pattern, repl, label in edits:
        new, n = re.subn(pattern, repl, s, count=1, flags=re.S)
        if n != 1:
            print(f"FAIL {label}")
            sys.exit(1)
        s = new
        print(f"ok   {label}")
    open(path, "w", encoding="utf-8", newline="\n").write(s)


# ---------------------------------------------------------------- fx.rs
patch(
    r"src\fx.rs",
    [
        (
            r"/// Distance between two positions on a ring",
            """/// Global modifiers applied after an animation produces its frame.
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

/// Distance between two positions on a ring""",
            "Mods struct",
        ),
        (
            r"    /// Render one frame of `n` LEDs at time `t` \(seconds since start\)\.",
            """    /// Render one frame with the global modifiers applied. Speed scales time,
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

    /// Render one frame of `n` LEDs at time `t` (seconds since start).""",
            "render()",
        ),
    ],
)

# ---------------------------------------------------------------- config.rs
patch(
    r"src\config.rs",
    [
        (
            r"    pub anim: Option<String>,\n    pub color: Option<String>,\n\}",
            "    pub anim: Option<String>,\n    pub color: Option<String>,\n    pub saturation: Option<f32>,\n    pub brightness: Option<f32>,\n    pub speed: Option<f32>,\n}",
            "Defaults fields",
        ),
        (
            r'                "color" if !val\.is_empty\(\) => d\.color = Some\(val\.to_string\(\)\),',
            """                "color" if !val.is_empty() => d.color = Some(val.to_string()),
                "saturation" => d.saturation = val.parse().ok(),
                "brightness" => d.brightness = val.parse().ok(),
                "speed" => d.speed = val.parse().ok(),""",
            "Defaults load",
        ),
        (
            r'''        "zone=\{\}\\nleds=\{\}\\nanim=\{\}\\ncolor=\{\}\\n",
        d\.zone\.map\(\|v\| v\.to_string\(\)\)\.unwrap_or_default\(\),
        d\.leds\.map\(\|v\| v\.to_string\(\)\)\.unwrap_or_default\(\),
        d\.anim\.clone\(\)\.unwrap_or_default\(\),
        d\.color\.clone\(\)\.unwrap_or_default\(\)''',
            '''        "zone={}\\nleds={}\\nanim={}\\ncolor={}\\nsaturation={}\\nbrightness={}\\nspeed={}\\n",
        d.zone.map(|v| v.to_string()).unwrap_or_default(),
        d.leds.map(|v| v.to_string()).unwrap_or_default(),
        d.anim.clone().unwrap_or_default(),
        d.color.clone().unwrap_or_default(),
        d.saturation.map(|v| format!("{v:.2}")).unwrap_or_default(),
        d.brightness.map(|v| format!("{v:.2}")).unwrap_or_default(),
        d.speed.map(|v| format!("{v:.2}")).unwrap_or_default()''',
            "Defaults save",
        ),
    ],
)
