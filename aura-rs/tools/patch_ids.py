import sys
p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")
a = "        egui::ScrollArea::vertical()\n            .max_height(list_h)"
b = "        egui::ScrollArea::vertical()\n            .id_salt(\"rail_scroll\")\n            .max_height(list_h)"
assert a in s, "rail anchor"
s = s.replace(a, b, 1)
a2 = "        egui::ScrollArea::vertical()\n            .auto_shrink([false, false])"
b2 = "        egui::ScrollArea::vertical()\n            .id_salt(\"main_scroll\")\n            .auto_shrink([false, false])"
assert a2 in s, "main anchor"
s = s.replace(a2, b2, 1)
open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
