"""Stage 2a (GUI) part 3: the fields and render() call that stage2b never
wrote (that script exited before saving). Global saturation is `sat_scale`
to avoid colliding with the picker's HSV `sat`."""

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


rep(
    "    fw_sent: Option<usize>,\n    scrolled: bool,\n    link: Link,\n}",
    "    fw_sent: Option<usize>,\n    scrolled: bool,\n    /// Global modifiers applied on top of every animation.\n    sat_scale: f32,\n    bright: f32,\n    speed: f32,\n    link: Link,\n}",
    "App fields",
)

rep(
    "            fw_sent: None,\n            scrolled: false,\n            link,",
    "            fw_sent: None,\n            scrolled: false,\n            sat_scale: d.saturation.unwrap_or(1.0),\n            bright: d.brightness.unwrap_or(1.0),\n            speed: d.speed.unwrap_or(1.0),\n            link,",
    "App init",
)

rep(
    """    fn frame_colors(&self) -> Vec<Rgb> {
        self.anim()
            .frame(self.start.elapsed().as_secs_f32(), self.leds)
    }""",
    """    fn mods(&self) -> fx::Mods {
        fx::Mods {
            saturation: self.sat_scale,
            brightness: self.bright,
            speed: self.speed,
        }
    }

    fn frame_colors(&self) -> Vec<Rgb> {
        self.anim()
            .render(self.start.elapsed().as_secs_f32(), self.leds, self.mods())
    }""",
    "frame_colors",
)

rep(
    "            saturation: Some(self.sat),\n            brightness: Some(self.bright),\n            speed: Some(self.speed),",
    "            saturation: Some(self.sat_scale),\n            brightness: Some(self.bright),\n            speed: Some(self.speed),",
    "persist fields",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
