"""Disable modifiers for firmware effects; add the settings panel."""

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


# --- 1) modifiers greyed out for firmware effects -------------------------
rep(
    """                let mut tuned = false;
                let mut sat_pct = self.sat_scale * 100.0;
                let mut bright_pct = self.bright * 100.0;
                let mut speed_pct = self.speed * 100.0;

                tuned |= channel_w(ui, "饱和", &mut sat_pct, 100.0, Color32::from_rgb(0x6b, 0x74, 0x8a), 30.0, false);
                tuned |= channel_w(ui, "明度", &mut bright_pct, 100.0, Color32::from_rgb(0xa3, 0xa9, 0xb8), 30.0, false);
                tuned |= channel_w(ui, "速度", &mut speed_pct, 400.0, Color32::from_rgb(0x5e, 0xa8, 0xff), 30.0, false);

                if tuned {""",
    """                let mut tuned = false;
                let mut sat_pct = self.sat_scale * 100.0;
                let mut bright_pct = self.bright * 100.0;
                let mut speed_pct = self.speed * 100.0;

                // A firmware effect runs inside the controller: it never sees
                // these values, so the controls are shown disabled rather than
                // pretending to work.
                let is_fw = matches!(self.pick, Pick::Fw(_));
                ui.add_enabled_ui(!is_fw, |ui| {
                    tuned |= channel_w(ui, "饱和", &mut sat_pct, 100.0, Color32::from_rgb(0x6b, 0x74, 0x8a), 30.0, false);
                    tuned |= channel_w(ui, "明度", &mut bright_pct, 100.0, Color32::from_rgb(0xa3, 0xa9, 0xb8), 30.0, false);
                    tuned |= channel_w(ui, "速度", &mut speed_pct, 400.0, Color32::from_rgb(0x5e, 0xa8, 0xff), 30.0, false);
                });
                if is_fw {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("固件效果在控制器内运行，这三项对它不生效")
                            .size(11.0)
                            .color(MUTED),
                    );
                }

                if tuned {""",
    "disable modifiers for fw",
)

# --- 2) settings button in the rail ---------------------------------------
rep(
    """        if let Some(idx) = theme_picker(ui, self.theme_idx) {""",
    """        ui.add_space(4.0);
        let (settings_hit, _) = row(ui, "设置", false);
        if settings_hit {
            self.settings_open = true;
        }

        if let Some(idx) = theme_picker(ui, self.theme_idx) {""",
    "settings button",
)

# --- 3) the window --------------------------------------------------------
rep(
    """        {
            let mut main = ui.new_child(
                egui::UiBuilder::new().max_rect(main_rect.shrink(PAD)),
            );
            main.set_clip_rect(main_rect);
            self.main_body(&mut main);
        }
    }
}""",
    """        {
            let mut main = ui.new_child(
                egui::UiBuilder::new().max_rect(main_rect.shrink(PAD)),
            );
            main.set_clip_rect(main_rect);
            self.main_body(&mut main);
        }

        if self.settings_open {
            let ctx = ui.ctx().clone();
            self.settings_window(&ctx);
        }
    }
}""",
    "settings window call",
)

# --- 4) window body -------------------------------------------------------
rep(
    "impl App {\n    fn rail_body(&mut self, ui: &mut egui::Ui) {",
    '''impl App {
    fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.settings_open;
        let fw = match &self.link {
            Link::Direct { ctl, .. } if !ctl.firmware.is_empty() => ctl.firmware.clone(),
            _ => "—".to_string(),
        };
        egui::Window::new("设置")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(330.0)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);

                let mut auto = self.autostart;
                if ui
                    .checkbox(&mut auto, "开机自启（登录后在后台运行守护进程）")
                    .changed()
                {
                    if crate::ffi::set_autostart(auto) {
                        self.autostart = auto;
                    }
                }

                ui.horizontal(|ui| {
                    ui.label(RichText::new("帧率").size(12.0).color(TEXT2));
                    if segmented(ui, "60", self.fps == 60) {
                        self.fps = 60;
                        self.persist();
                    }
                    ui.add_space(2.0);
                    if segmented(ui, "120", self.fps == 120) {
                        self.fps = 120;
                        self.persist();
                    }
                });

                ui.horizontal(|ui| {
                    ui.label(RichText::new("灯珠数").size(12.0).color(TEXT2));
                    let mut n = self.leds as f32;
                    if ui
                        .add(egui::DragValue::new(&mut n).range(1.0..=64.0).speed(1.0))
                        .changed()
                    {
                        self.leds = n as usize;
                        self.persist();
                    }
                });

                ui.separator();
                ui.label(RichText::new("关于").size(11.0).color(MUTED));
                ui.label(
                    RichText::new(format!(
                        "aura-rs {}  ·  固件 {}  ·  {}",
                        env!("CARGO_PKG_VERSION"),
                        fw,
                        self.board
                    ))
                    .size(11.0)
                    .color(TEXT2),
                );
            });
        self.settings_open = open;
    }

    fn rail_body(&mut self, ui: &mut egui::Ui) {''',
    "settings window body",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
