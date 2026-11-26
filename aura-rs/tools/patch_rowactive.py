import sys
p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
old = "fn settings_row(ui: &mut egui::Ui) -> bool {\n    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());\n    if resp.hovered() {"
assert old in s
s = s.replace(old, "fn settings_row(ui: &mut egui::Ui, active: bool) -> bool {\n    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());\n    if active {\n        ui.painter()\n            .rect_filled(rect, CornerRadius::same(8), raised());\n    } else if resp.hovered() {", 1)
s = s.replace("    let color = if resp.hovered() { TEXT } else { TEXT2 };", "    let color = if active || resp.hovered() { TEXT } else { TEXT2 };", 1)
s = s.replace("        if settings_row(ui) {", "        if settings_row(ui, self.page == Page::Settings) {", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
