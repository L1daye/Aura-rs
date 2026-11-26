"""Two-page navigation: main / settings, with a crossfade, a gear entry point
at the bottom of the rail, and the frame-rate switch moved under 调节."""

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


# --- page state ------------------------------------------------------------
rep(
    "#[derive(PartialEq, Clone, Copy)]\nenum Pick {",
    "#[derive(PartialEq, Clone, Copy)]\nenum Page {\n    Main,\n    Settings,\n}\n\n#[derive(PartialEq, Clone, Copy)]\nenum Pick {",
    "Page enum",
)
rep(
    "    settings_open: bool,\n    autostart: bool,",
    "    page: Page,\n    autostart: bool,",
    "App.page",
)
rep(
    '            settings_open: std::env::var_os("AURA_OPEN_SETTINGS").is_some(),',
    '            page: if std::env::var_os("AURA_OPEN_SETTINGS").is_some() {\n                Page::Settings\n            } else {\n                Page::Main\n            },',
    "App.page init",
)

# --- page switch in ui() ---------------------------------------------------
rep(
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
    """        // Crossfade between the two pages: the outgoing one drifts left and
        // fades, the incoming one rises into place. One curve, 180 ms.
        let t = ui.ctx().animate_value_with_time(
            egui::Id::new("page_fade"),
            if self.page == Page::Settings { 1.0 } else { 0.0 },
            0.18,
        );
        let content = main_rect.shrink(PAD);

        if t < 0.999 {
            let mut main = ui.new_child(
                egui::UiBuilder::new().max_rect(content.translate(Vec2::new(-36.0 * t, 0.0))),
            );
            main.set_clip_rect(main_rect);
            main.set_opacity(1.0 - t);
            self.main_body(&mut main);
        }
        if t > 0.001 {
            let mut settings = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(content.translate(Vec2::new(36.0 * (1.0 - t), 8.0 * (1.0 - t)))),
            );
            settings.set_clip_rect(main_rect);
            settings.set_opacity(t);
            self.settings_body(&mut settings);
        }
    }
}""",
    "page dispatch",
)

# --- settings window becomes a page ---------------------------------------
start = s.index("    fn settings_window(&mut self, ctx: &egui::Context) {")
end = s.index("    fn rail_body(&mut self, ui: &mut egui::Ui) {")
s = s[:start] + '''    fn settings_body(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        ui.horizontal(|ui| {
            ui.label(RichText::new("设置").size(22.0).color(TEXT));
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new("影响整个程序，写入 aura-rs.defaults.txt")
                .size(12.0)
                .color(MUTED),
        );
        ui.add_space(24.0);

        egui::Frame::NONE
            .fill(card())
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());

                let mut auto = self.autostart;
                if ui
                    .checkbox(&mut auto, "开机自启（登录后在后台运行守护进程）")
                    .changed()
                {
                    if crate::ffi::set_autostart(auto) {
                        self.autostart = auto;
                    }
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "只负责登录后拉起守护进程；LightingService 需要单独停用（见 scripts）。",
                    )
                    .size(11.0)
                    .color(MUTED),
                );

                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("灯珠数").size(12.0).color(TEXT2));
                    ui.add_space(12.0);
                    let mut n = self.leds as f32;
                    if ui
                        .add(egui::DragValue::new(&mut n).range(1.0..=64.0).speed(1.0))
                        .changed()
                    {
                        self.leds = n as usize;
                        self.persist();
                    }
                    ui.add_space(12.0);
                    ui.label(RichText::new("与灯带实际颗数一致").size(11.0).color(MUTED));
                });
            });

        ui.add_space(16.0);
        egui::Frame::NONE
            .fill(card())
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("关于").size(12.0).color(MUTED));
                ui.add_space(8.0);
                kv(ui, "版本", env!("CARGO_PKG_VERSION"));
                let fw = match &self.link {
                    Link::Direct { ctl, .. } if !ctl.firmware.is_empty() => ctl.firmware.clone(),
                    _ => "—".to_string(),
                };
                kv(ui, "固件", &fw);
                kv(ui, "主板", &self.board);
                kv(ui, "控制器", "0B05:19AF");
            });

        ui.add_space(24.0);
        if ui
            .add(
                egui::Button::new(RichText::new("返回").size(14.0).color(TEXT))
                    .fill(raised())
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(96.0, 34.0)),
            )
            .clicked()
        {
            self.page = Page::Main;
        }
    }

''' + s[end:]

# --- gear icon + settings row in the rail --------------------------------
rep(
    '''        ui.add_space(4.0);
        let (settings_hit, _) = row(ui, "设置", false);
        if settings_hit {
            self.settings_open = true;
        }

        if let Some(idx) = theme_picker(ui, self.theme_idx) {
            self.theme_idx = idx;
            THEME.store(idx, std::sync::atomic::Ordering::Relaxed);
            install_style(ui.ctx());
            self.persist();
        }''',
    '''        if let Some(idx) = theme_picker(ui, self.theme_idx) {
            self.theme_idx = idx;
            THEME.store(idx, std::sync::atomic::Ordering::Relaxed);
            install_style(ui.ctx());
            self.persist();
        }

        // Bottom-right corner of the rail.
        ui.add_space(10.0);
        if settings_row(ui) {
            self.page = Page::Settings;
        }''',
    "rail settings entry",
)

# --- widgets --------------------------------------------------------------
rep(
    "fn kv(ui: &mut egui::Ui, key: &str, val: &str) {",
    '''/// A gear drawn with strokes, so it stays crisp at 14 px.
fn gear_icon(ui: &egui::Ui, rect: Rect, color: Color32) {
    let c = rect.center();
    let r = rect.width() * 0.30;
    let p = ui.painter();
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        let (s, co) = a.sin_cos();
        let d = Vec2::new(co, s);
        let t = Vec2::new(-s, co) * (r * 0.28);
        let base = c + d * (r * 0.95);
        let tip = c + d * (r * 1.42);
        p.line_segment([base - t, tip - t], Stroke::new(1.6, color));
        p.line_segment([base + t, tip + t], Stroke::new(1.6, color));
    }
    p.circle_stroke(c, r, Stroke::new(1.6, color));
    p.circle_stroke(c, r * 0.38, Stroke::new(1.6, color));
}

/// Settings entry, right-aligned with its gear.
fn settings_row(ui: &mut egui::Ui) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), Color32::from_white_alpha(6));
    }
    let color = if resp.hovered() { TEXT } else { TEXT2 };
    let gear = Rect::from_center_size(
        egui::pos2(rect.right() - 10.0, rect.center().y),
        Vec2::splat(15.0),
    );
    gear_icon(ui, gear, color);
    ui.painter().text(
        egui::pos2(gear.left() - 10.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "设置",
        FontId::proportional(14.0),
        color,
    );
    resp.clicked()
}

fn kv(ui: &mut egui::Ui, key: &str, val: &str) {''',
    "gear widgets",
)

# --- frame rate under 调节 ------------------------------------------------
rep(
    """        ui.add_space(16.0);

        // --- status ---------------------------------------------------------""",
    """        ui.add_space(12.0);

        // --- frame rate ------------------------------------------------------
        ui.horizontal(|ui| {
            ui.label(RichText::new("帧率").size(12.0).color(MUTED));
            ui.add_space(10.0);
            if segmented(ui, "60", self.fps == 60) {
                self.fps = 60;
                self.persist();
            }
            ui.add_space(2.0);
            if segmented(ui, "120", self.fps == 120) {
                self.fps = 120;
                self.persist();
            }
            ui.add_space(10.0);
            ui.label(
                RichText::new("实测上限约 130 fps")
                    .size(11.0)
                    .color(MUTED),
            );
        });

        ui.add_space(16.0);

        // --- status ---------------------------------------------------------""",
    "fps row",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
