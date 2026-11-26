import sys
p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
old = "            .default_width(330.0)\n            .show(ctx, |ui| {"
assert old in s, "anchor"
s = s.replace(old, "            .default_width(330.0)\n            .anchor(egui::Align2::CENTER_CENTER, Vec2::new(120.0, 0.0))\n            .show(ctx, |ui| {", 1)
old2 = "let list_h = (ui.available_height() - 178.0).max(150.0);"
assert old2 in s, "list height"
s = s.replace(old2, "let list_h = (ui.available_height() - 212.0).max(150.0);", 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
