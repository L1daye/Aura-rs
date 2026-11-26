import sys

p = r"src\config.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")


def rep(old, new, label):
    global s
    if old not in s:
        print(f"FAIL {label}")
        sys.exit(1)
    s = s.replace(old, new, 1)
    print(f"ok   {label}")


rep(
    "    pub color: Option<String>,\n    pub saturation: Option<f32>,",
    "    pub color: Option<String>,\n    pub color2: Option<String>,\n    pub saturation: Option<f32>,",
    "color2 field",
)
rep(
    '                "color" if !val.is_empty() => d.color = Some(val.to_string()),',
    '                "color" if !val.is_empty() => d.color = Some(val.to_string()),\n                "color2" if !val.is_empty() => d.color2 = Some(val.to_string()),',
    "color2 load",
)
rep(
    "    pub fn color_rgb(&self) -> Option<Rgb> {\n        self.color.as_deref().and_then(Rgb::parse)\n    }",
    "    pub fn color_rgb(&self) -> Option<Rgb> {\n        self.color.as_deref().and_then(Rgb::parse)\n    }\n\n    pub fn color2_rgb(&self) -> Option<Rgb> {\n        self.color2.as_deref().and_then(Rgb::parse)\n    }",
    "color2_rgb",
)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
