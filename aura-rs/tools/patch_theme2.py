"""Theme picker UI + persistence."""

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
            "    pub speed: Option<f32>,\n}",
            "    pub speed: Option<f32>,\n    pub theme: Option<usize>,\n}",
            "theme field",
        ),
        (
            '                "speed" => d.speed = val.parse().ok(),',
            '                "speed" => d.speed = val.parse().ok(),\n                "theme" => d.theme = val.parse().ok(),',
            "theme load",
        ),
        (
            '        d.speed.map(|v| format!("{v:.2}")).unwrap_or_default()\n    );',
            '        d.speed.map(|v| format!("{v:.2}")).unwrap_or_default()\n    );\n    let text = format!("{text}theme={}\\n", d.theme.map(|v| v.to_string()).unwrap_or_default());',
            "theme save",
        ),
    ],
)

patch(
    r"src\gui.rs",
    [
        ("    board: String,\n    link: Link,\n}", "    board: String,\n    theme_idx: usize,\n    link: Link,\n}", "App.theme_idx"),
        (
            "            board: crate::ffi::registry_string(",
            "            theme_idx,\n            board: crate::ffi::registry_string(",
            "App.theme_idx init",
        ),
        (
            "        let d = config::load();\n        let mut initial = Pick::Anim(7);",
            "        let d = config::load();\n        let theme_idx = d.theme.unwrap_or(0).min(PALETTES.len() - 1);\n        THEME.store(theme_idx, std::sync::atomic::Ordering::Relaxed);\n        let mut initial = Pick::Anim(7);",
            "theme from config",
        ),
        (
            "            speed: Some(self.speed),",
            "            speed: Some(self.speed),\n            theme: Some(self.theme_idx),",
            "persist theme",
        ),
        (
            '        kv(ui, "固件", &fw);',
            '''        kv(ui, "固件", &fw);''',
            "hardware anchor",
        ),
        # theme picker widget
        (
            "fn kv(ui: &mut egui::Ui, key: &str, val: &str) {",
            '''/// Four palette dots; returns the newly chosen index.
fn theme_picker(ui: &mut egui::Ui, current: usize) -> Option<usize> {
    let mut picked = None;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        "主题",
        FontId::proportional(12.0),
        MUTED,
    );
    let mut x = rect.right() - PALETTES.len() as f32 * 26.0 + 8.0;
    for (i, p) in PALETTES.iter().enumerate() {
        let cell = Rect::from_center_size(
            egui::pos2(x + 8.0, rect.center().y),
            Vec2::splat(16.0),
        );
        let resp = ui.interact(cell, ui.id().with(("theme", i)), Sense::click());
        ui.painter().circle_filled(cell.center(), 8.0, p.accent);
        ui.painter().circle_stroke(
            cell.center(),
            8.0,
            Stroke::new(
                if i == current { 1.5 } else { 1.0 },
                if i == current {
                    TEXT
                } else if resp.hovered() {
                    Color32::from_white_alpha(90)
                } else {
                    Color32::from_white_alpha(28)
                },
            ),
        );
        if resp.clicked() && i != current {
            picked = Some(i);
        }
        x += 26.0;
    }
    picked
}

fn kv(ui: &mut egui::Ui, key: &str, val: &str) {''',
            "theme_picker widget",
        ),
        # use it in the rail
        (
            "        if !self.board.is_empty() {\n            kv(ui, \"主板\", &self.board);\n        }",
            '''        if !self.board.is_empty() {
            kv(ui, "主板", &self.board);
        }
        ui.add_space(8.0);
        if let Some(idx) = theme_picker(ui, self.theme_idx) {
            self.theme_idx = idx;
            THEME.store(idx, std::sync::atomic::Ordering::Relaxed);
            install_style(ui.ctx());
            self.persist();
        }''',
            "theme row",
        ),
    ],
)
