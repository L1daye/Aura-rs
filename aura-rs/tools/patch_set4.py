import sys
p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
assert "    fps: u64," not in s
old = "    speed: f32,\n    board: String,"
assert old in s, "fields anchor"
s = s.replace(old, "    speed: f32,\n    fps: u64,\n    settings_open: bool,\n    autostart: bool,\n    board: String,", 1)
old2 = "            speed: d.speed.unwrap_or(1.0),\n            theme_idx,"
assert old2 in s, "init anchor"
s = s.replace(old2, "            speed: d.speed.unwrap_or(1.0),\n            fps: d.fps.unwrap_or(60).clamp(30, 240),\n            settings_open: false,\n            autostart: crate::ffi::autostart_enabled(),\n            theme_idx,", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
