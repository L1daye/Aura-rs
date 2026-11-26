"""Patch gui.rs for the new effect lists and firmware effects."""

import io
import re
import sys

path = r"src\gui.rs"
src = open(path, "r", encoding="utf-8", newline="").read()
src = src.replace("\r\n", "\n")


def sub_once(pattern, repl, label, flags=re.S):
    global src
    new, n = re.subn(pattern, repl, src, count=1, flags=flags)
    if n != 1:
        print(f"FAIL {label}")
        sys.exit(1)
    src = new
    print(f"ok   {label}")


# 1) imports
sub_once(
    r"use crate::fx::Animation;",
    "use crate::fx::Animation;\nuse crate::proto::Effect;",
    "import Effect",
)

# 2) replace the static ANIMS table with helpers
old_table = re.search(r"#\[derive\(Clone, Copy\)\]\nstruct Anim \{.*?\n\];\n", src, re.S)
if not old_table:
    print("FAIL ANIMS table")
    sys.exit(1)
new_table = '''/// Firmware effect names in the vendor UI's words.
fn fw_label(id: &str) -> &'static str {
    match id {
        "off" => "熄灭",
        "static" => "常亮",
        "breathing" => "呼吸",
        "flashing" => "闪烁",
        "spectrum-cycle" => "色轮",
        "rainbow" => "彩虹",
        "rainbow-breathing" => "彩息",
        "chase-fade" => "渐隐追逐",
        "spectrum-cycle-chase-fade" => "追逐渐隐",
        "chase" => "追逐",
        "spectrum-cycle-chase" => "彩流追逐",
        "wave" => "波浪",
        "rainbow-pulse" => "彩脉冲",
        "random-flicker" => "随机闪",
        "music" => "音乐",
        "gentle-transition" => "渐变过渡",
        "wave-propagation" => "波纹扩散",
        "wave-propagation-pause" => "波纹停顿",
        "red-pulse" => "红脉冲",
        "direct" => "直连",
        _ => "效果",
    }
}

fn anim_uses_color(id: &str) -> bool {
    matches!(
        id,
        "static"
            | "breathing"
            | "pulse"
            | "heartbeat"
            | "breathe-gradient"
            | "candle"
            | "chase"
            | "bounce"
            | "radar"
            | "meter"
            | "wave"
            | "aurora"
            | "sparkle"
    )
}

fn fw_uses_color(id: &str) -> bool {
    matches!(
        id,
        "static" | "breathing" | "flashing" | "red-pulse" | "wave-propagation"
    )
}
'''
src = src[: old_table.start()] + new_table + src[old_table.end():]
print("ok   ANIMS table")

# 3) selection type + App fields
sub_once(
    r"#\[derive\(PartialEq, Clone, Copy\)\]\nenum Chan \{\n    Rgb,\n    Hsv,\n\}\n",
    '''#[derive(PartialEq, Clone, Copy)]
enum Chan {
    Rgb,
    Hsv,
}

#[derive(PartialEq, Clone, Copy)]
enum Pick {
    Anim(usize),
    Fw(usize),
}
''',
    "Pick enum",
)

sub_once(r"struct App \{\n    sel: usize,\n", "struct App {\n    pick: Pick,\n", "App.pick")
sub_once(
    r"    last_send: Instant,\n    link: Link,\n\}",
    "    last_send: Instant,\n    fw_sent: Option<usize>,\n    link: Link,\n}",
    "App.fw_sent",
)
sub_once(
    r"            sel,\n            chan: Chan::Rgb,",
    "            pick: initial,\n            chan: Chan::Rgb,",
    "App init field",
)
sub_once(
    r"            last_send: Instant::now\(\) - Duration::from_secs\(1\),\n            link,",
    "            last_send: Instant::now() - Duration::from_secs(1),\n            fw_sent: None,\n            link,",
    "App init fw_sent",
)

# 4) initial selection computed from config
sub_once(
    r"""        let d = config::load\(\);
        let mut sel = 4; // bounce
        if let Some\(name\) = d\.anim\.as_deref\(\) \{
            if let Some\(i\) = ANIMS\.iter\(\)\.position\(\|a\| a\.id == name\) \{
                sel = i;
            \}
        \}""",
    """        let d = config::load();
        let mut initial = Pick::Anim(7);
        if let Some(name) = d.anim.as_deref() {
            if let Some(rest) = name.strip_prefix("fw:") {
                if let Some(i) = Effect::all().iter().position(|(n, _)| *n == rest) {
                    initial = Pick::Fw(i);
                }
            } else if let Some(i) = Animation::names().iter().position(|(n, _)| *n == name) {
                initial = Pick::Anim(i);
            }
        }""",
    "initial pick",
)

# 5) anim()/frame_colors() based on pick
sub_once(
    r"""    fn anim\(&self\) -> Animation \{
        Animation::parse\(ANIMS\[self\.sel\]\.id, self\.color\)\.unwrap_or\(Animation::Off\)
    \}""",
    """    fn anim(&self) -> Animation {
        match self.pick {
            Pick::Anim(i) => {
                Animation::parse(Animation::names()[i].0, self.color).unwrap_or(Animation::Off)
            }
            // Firmware effects run on the controller; the preview shows a close
            // local match so the strip and the window do not disagree wildly.
            Pick::Fw(i) => match Effect::all()[i].0 {
                "off" => Animation::Off,
                "static" => Animation::Static(self.color),
                "breathing" | "rainbow-breathing" => Animation::Breathing {
                    color: self.color,
                    period: 3.0,
                },
                "flashing" | "red-pulse" => Animation::Heartbeat { color: self.color },
                "rainbow" => Animation::Rainbow {
                    cycles_per_sec: 0.1,
                    spread: 360.0,
                },
                "spectrum-cycle" | "spectrum-cycle-chase" => Animation::SpectrumCycle {
                    cycles_per_sec: 0.1,
                },
                "wave" | "wave-propagation" => Animation::Wave { color: self.color },
                _ => Animation::Static(self.color),
            },
        }
    }

    fn uses_color(&self) -> bool {
        match self.pick {
            Pick::Anim(i) => anim_uses_color(Animation::names()[i].0),
            Pick::Fw(i) => fw_uses_color(Effect::all()[i].0),
        }
    }""",
    "anim()",
)

# 6) persist()
sub_once(
    r"""            anim: Some\(ANIMS\[self\.sel\]\.id\.to_string\(\)\),""",
    """            anim: Some(match self.pick {
                Pick::Anim(i) => Animation::names()[i].0.to_string(),
                Pick::Fw(i) => format!("fw:{}", Effect::all()[i].0),
            }),""",
    "persist()",
)

# 7) rail list rendering
sub_once(
    r"""        let mut pick: Option<usize> = None;
        for \(i, a\) in ANIMS\.iter\(\)\.enumerate\(\) \{
            if row\(ui, a\.label, i == self\.sel\) \{
                pick = Some\(i\);
            \}
        \}
        if let Some\(i\) = pick \{
            self\.sel = i;
            self\.persist\(\);
        \}""",
    """        let mut pick: Option<Pick> = None;
        let anims = Animation::names();
        let fws = Effect::all();
        let list_h = (ui.available_height() - 132.0).max(160.0);
        egui::ScrollArea::vertical()
            .max_height(list_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                for (i, (_, label)) in anims.iter().enumerate() {
                    if row(ui, label, self.pick == Pick::Anim(i)) {
                        pick = Some(Pick::Anim(i));
                    }
                }
                ui.add_space(20.0);
                section_label(ui, "固件效果");
                for (i, (id, _)) in fws.iter().enumerate() {
                    if row(ui, fw_label(id), self.pick == Pick::Fw(i)) {
                        pick = Some(Pick::Fw(i));
                    }
                }
            });
        if let Some(p) = pick {
            if p != self.pick {
                self.pick = p;
                self.fw_sent = None;
                self.persist();
            }
        }""",
    "rail list",
)

# 8) uses_color usage in the colour card
sub_once(
    r"if !ANIMS\[self\.sel\]\.uses_color \{",
    "if !self.uses_color() {",
    "uses_color call",
)

# 9) logic(): firmware effects are sent once, not streamed
sub_once(
    r"""        if let Link::Direct \{ ctl, zone_idx, \.\. \} = &self\.link \{
            if self\.last_send\.elapsed\(\) >= Duration::from_millis\(1000 / FPS\) \{
                if let Some\(z\) = ctl\.zones\.get\(\*zone_idx\)\.cloned\(\) \{
                    let frame = self\.frame_colors\(\);
                    let _ = ctl\.send_direct\(&z, &frame\);
                \}
                self\.last_send = Instant::now\(\);
            \}
        \}""",
    """        if let Link::Direct { ctl, zone_idx, .. } = &self.link {
            if let Pick::Fw(i) = self.pick {
                // One command puts the channel into that firmware effect.
                if self.fw_sent != Some(i) {
                    if let (Some(z), Some((name, _))) =
                        (ctl.zones.get(*zone_idx).cloned(), Effect::all().get(i))
                    {
                        if let Some(e) = Effect::from_name(name) {
                            let _ = ctl.send_effect(&z, e, self.color);
                        }
                    }
                    self.fw_sent = Some(i);
                }
            } else if self.last_send.elapsed() >= Duration::from_millis(1000 / FPS) {
                if let Some(z) = ctl.zones.get(*zone_idx).cloned() {
                    let frame = self.frame_colors();
                    let _ = ctl.send_direct(&z, &frame);
                }
                self.last_send = Instant::now();
            }
        }""",
    "logic()",
)

# 10) note under the preview when a firmware effect is selected
sub_once(
    r"""                ui\.add_space\(12\.0\);
                led_strip\(ui, &frame\);""",
    """                ui.add_space(12.0);
                led_strip(ui, &frame);
                if matches!(self.pick, Pick::Fw(_)) {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("由控制器固件执行，上图为近似预览")
                            .size(11.0)
                            .color(MUTED),
                    );
                }""",
    "preview note",
)

open(path, "w", encoding="utf-8", newline="\n").write(src)
print("written")
