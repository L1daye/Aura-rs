"""GUI: second colour, an active-colour switch, and config plumbing."""

import sys


def patch(path, edits):
    s = open(path, encoding="utf-8", newline="").read().replace("\r\n", "\n")
    for old, new, label in edits:
        if old not in s:
            print(f"FAIL {label}")
            sys.exit(1)
        s = s.replace(old, new, 1)
        print(f"ok   {label}")
    open(path, "w", encoding="utf-8", newline="\n").write(s)


patch(
    r"src\config.rs",
    [
        (
            "    pub color: Option<String>,\n    pub saturation: Option<f32>,",
            "    pub color: Option<String>,\n    pub color2: Option<String>,\n    pub saturation: Option<f32>,",
            "color2 field",
        ),
        (
            '                "color" if !val.is_empty() => d.color = Some(val.to_string()),',
            '                "color" if !val.is_empty() => d.color = Some(val.to_string()),\n                "color2" if !val.is_empty() => d.color2 = Some(val.to_string()),',
            "color2 load",
        ),
        (
            '        "zone={}\\nleds={}\\nanim={}\\ncolor={}\\nsaturation={}\\nbrightness={}\\nspeed={}\\n",',
            '        "zone={}\\nleds={}\\nanim={}\\ncolor={}\\ncolor2={}\\nsaturation={}\\nbrightness={}\\nspeed={}\\n",',
            "color2 format",
        ),
        (
            "        d.color.clone().unwrap_or_default(),\n        d.saturation.map(|v| format!(\"{v:.2}\")).unwrap_or_default(),",
            "        d.color.clone().unwrap_or_default(),\n        d.color2.clone().unwrap_or_default(),\n        d.saturation.map(|v| format!(\"{v:.2}\")).unwrap_or_default(),",
            "color2 arg",
        ),
        (
            "    pub fn color_rgb(&self) -> Option<Rgb> {\n        self.color.as_deref().and_then(Rgb::parse)\n    }",
            "    pub fn color_rgb(&self) -> Option<Rgb> {\n        self.color.as_deref().and_then(Rgb::parse)\n    }\n\n    pub fn color2_rgb(&self) -> Option<Rgb> {\n        self.color2.as_deref().and_then(Rgb::parse)\n    }",
            "color2_rgb",
        ),
    ],
)

patch(
    r"src\gui.rs",
    [
        ("    color: Rgb,\n    hue: f32,", "    color: Rgb,\n    color2: Rgb,\n    editing_alt: bool,\n    hue: f32,", "App color2"),
        (
            "        let (h, s, v) = color.to_hsv();",
            "        let (h, s, v) = color.to_hsv();\n        let color2 = d.color2_rgb().unwrap_or_else(|| {\n            let (h2, s2, v2) = color.to_hsv();\n            Rgb::from_hsv(h2 + 180.0, s2.max(0.55), v2.max(0.55))\n        });",
            "color2 init",
        ),
        (
            "            color,\n            hue: h,",
            "            color,\n            color2,\n            editing_alt: false,\n            hue: h,",
            "App init color2",
        ),
        # anim() uses both colours
        (
            '                Animation::parse(Animation::names()[i].0, self.color).unwrap_or(Animation::Off)',
            '                Animation::parse2(Animation::names()[i].0, self.color, self.color2)\n                    .unwrap_or(Animation::Off)',
            "anim parse2",
        ),
        # firmware preview mapping
        (
            '                "wave" | "wave-propagation" => Animation::Wave { color: self.color },',
            '                "wave" | "wave-propagation" => Animation::Wave {\n                    c1: self.color,\n                    c2: self.color2,\n                },',
            "fw wave preview",
        ),
        # persist
        (
            '''            saturation: Some(self.sat_scale),''',
            '''            color2: Some(format!(
                "{:02x}{:02x}{:02x}",
                self.color2.r, self.color2.g, self.color2.b
            )),
            saturation: Some(self.sat_scale),''',
            "persist color2",
        ),
        # active colour helpers
        (
            "    fn set_color(&mut self, c: Rgb) {\n        self.color = c;",
            """    /// The colour the picker is editing.
    fn active_color(&self) -> Rgb {
        if self.editing_alt {
            self.color2
        } else {
            self.color
        }
    }

    fn store_color(&mut self, c: Rgb) {
        if self.editing_alt {
            self.color2 = c;
        } else {
            self.color = c;
        }
    }

    fn set_color(&mut self, c: Rgb) {
        self.store_color(c);""",
            "active colour helpers",
        ),
    ],
)
