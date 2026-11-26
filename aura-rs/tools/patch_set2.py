"""GUI settings state (fps, panel, autostart)."""

import sys

p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")


def rep(old, new, label):
    global s
    if old not in s:
        print(f"FAIL {label}")
        sys.exit(1)
    s = s.replace(old, new, 1)
    print(f"ok   {label}")


rep("const FPS: u64 = 60;", "const DEFAULT_FPS: u64 = 60;", "fps const")
rep(
    "    speed: f32,\n    board: String,",
    "    speed: f32,\n    fps: u64,\n    settings_open: bool,\n    autostart: bool,\n    board: String,",
    "App fields",
)
rep(
    "            speed: d.speed.unwrap_or(1.0),\n            theme_idx,",
    "            speed: d.speed.unwrap_or(1.0),\n            fps: d.fps.unwrap_or(DEFAULT_FPS).clamp(30, 240),\n            settings_open: false,\n            autostart: crate::ffi::autostart_enabled(),\n            theme_idx,",
    "App init",
)
rep(
    "            if self.last_send.elapsed() >= Duration::from_millis(1000 / FPS) {",
    "            if self.last_send.elapsed() >= Duration::from_millis(1000 / self.fps) {",
    "logic fps",
)
rep(
    'Link::Direct { .. } => format!("{FPS} fps"),',
    'Link::Direct { .. } => format!("{} fps", self.fps),',
    "status fps",
)
rep(
    "        ctx.request_repaint_after(Duration::from_millis(1000 / FPS));",
    "        ctx.request_repaint_after(Duration::from_millis(1000 / self.fps));",
    "repaint fps",
)
rep(
    "            speed: Some(self.speed),\n            theme: Some(self.theme_idx),",
    "            speed: Some(self.speed),\n            fps: Some(self.fps),\n            theme: Some(self.theme_idx),",
    "persist fps",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
