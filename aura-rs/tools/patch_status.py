import sys
p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")

# 1) close the scroll area BEFORE the status block
marker = "        // --- status ---------------------------------------------------------"
assert marker in s
s = s.replace(marker, "            });\n\n        ui.add_space(8.0);\n\n" + marker, 1)

# 2) drop the old closing after the status block
tail = """            FontId::proportional(11.0),
            MUTED,
        );
            });
    }
}"""
assert tail in s
s = s.replace(tail, """            FontId::proportional(11.0),
            MUTED,
        );
    }
}""", 1)

# 3) leave room for the status row
old = """        egui::ScrollArea::vertical()
            .id_salt("main_scroll")
            .auto_shrink([false, false])"""
assert old in s
s = s.replace(old, """        let status_h = 24.0;
        egui::ScrollArea::vertical()
            .id_salt("main_scroll")
            .max_height((ui.available_height() - status_h).max(120.0))
            .auto_shrink([false, false])""", 1)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("ok")
