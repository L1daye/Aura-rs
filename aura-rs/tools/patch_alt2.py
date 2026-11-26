"""Rewrite the config format! block cleanly, then finish the GUI colour work."""

import sys

p = r"src\config.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")

start = s.index("    let text = format!(")
end = s.index("    let mut last = String::from")
s = s[:start] + '''    let text = format!(
        "zone={}\\nleds={}\\nanim={}\\ncolor={}\\ncolor2={}\\nsaturation={}\\nbrightness={}\\nspeed={}\\n",
        d.zone.map(|v| v.to_string()).unwrap_or_default(),
        d.leds.map(|v| v.to_string()).unwrap_or_default(),
        d.anim.clone().unwrap_or_default(),
        d.color.clone().unwrap_or_default(),
        d.color2.clone().unwrap_or_default(),
        d.saturation.map(|v| format!("{v:.2}")).unwrap_or_default(),
        d.brightness.map(|v| format!("{v:.2}")).unwrap_or_default(),
        d.speed.map(|v| format!("{v:.2}")).unwrap_or_default()
    );
''' + s[end:]
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok   config save")

p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")


def rep(old, new, label):
    global s
    if old not in s:
        print(f"FAIL {label}")
        sys.exit(1)
    s = s.replace(old, new, 1)
    print(f"ok   {label}")


rep("    color: Rgb,\n    hue: f32,", "    color: Rgb,\n    color2: Rgb,\n    editing_alt: bool,\n    hue: f32,", "App color2")
rep(
    "        let (h, s, v) = color.to_hsv();",
    "        let (h, s, v) = color.to_hsv();\n        let color2 = d.color2_rgb().unwrap_or_else(|| {\n            let (h2, s2, v2) = color.to_hsv();\n            Rgb::from_hsv(h2 + 180.0, s2.max(0.55), v2.max(0.55))\n        });",
    "color2 init",
)
rep("            color,\n            hue: h,", "            color,\n            color2,\n            editing_alt: false,\n            hue: h,", "App init color2")
rep(
    '                Animation::parse(Animation::names()[i].0, self.color).unwrap_or(Animation::Off)',
    '                Animation::parse2(Animation::names()[i].0, self.color, self.color2)\n                    .unwrap_or(Animation::Off)',
    "anim parse2",
)
rep(
    '                "wave" | "wave-propagation" => Animation::Wave { color: self.color },',
    '                "wave" | "wave-propagation" => Animation::Wave {\n                    c1: self.color,\n                    c2: self.color2,\n                },',
    "fw wave preview",
)
rep(
    "            saturation: Some(self.sat_scale),",
    '''            color2: Some(format!(
                "{:02x}{:02x}{:02x}",
                self.color2.r, self.color2.g, self.color2.b
            )),
            saturation: Some(self.sat_scale),''',
    "persist color2",
)
rep(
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
)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
