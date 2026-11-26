"""Add the modifier card and make the main column scrollable."""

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


# 1) wrap the main column in a scroll area
rep(
    "    fn main_body(&mut self, ui: &mut egui::Ui) {\n        ui.spacing_mut().item_spacing = Vec2::ZERO;\n        let frame = self.frame_colors();",
    "    fn main_body(&mut self, ui: &mut egui::Ui) {\n        egui::ScrollArea::vertical()\n            .auto_shrink([false, false])\n            .show(ui, |ui| {\n        ui.spacing_mut().item_spacing = Vec2::ZERO;\n        let frame = self.frame_colors();",
    "scroll open",
)

rep(
    """        ui.painter().text(
            egui::pos2(rect.right(), rect.center().y),
            egui::Align2::RIGHT_CENTER,
            right,
            FontId::proportional(11.0),
            MUTED,
        );
    }
}""",
    """        ui.painter().text(
            egui::pos2(rect.right(), rect.center().y),
            egui::Align2::RIGHT_CENTER,
            right,
            FontId::proportional(11.0),
            MUTED,
        );
            });
    }
}""",
    "scroll close",
)

# 2) modifier card before the status line
rep(
    "        // --- status ---------------------------------------------------------",
    """        // --- modifiers -------------------------------------------------------
        egui::Frame::NONE
            .fill(CARD)
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("调节").size(13.0).color(TEXT2));
                ui.add_space(12.0);

                let mut tuned = false;
                let mut sat_pct = self.sat_scale * 100.0;
                let mut bright_pct = self.bright * 100.0;
                let mut speed_pct = self.speed * 100.0;

                tuned |= channel_w(ui, "饱和", &mut sat_pct, 100.0, Color32::from_rgb(0x6b, 0x74, 0x8a), 30.0, false);
                tuned |= channel_w(ui, "明度", &mut bright_pct, 100.0, Color32::from_rgb(0xa3, 0xa9, 0xb8), 30.0, false);
                tuned |= channel_w(ui, "速度", &mut speed_pct, 400.0, Color32::from_rgb(0x5e, 0xa8, 0xff), 30.0, false);

                if tuned {
                    self.sat_scale = (sat_pct / 100.0).clamp(0.0, 1.0);
                    self.bright = (bright_pct / 100.0).clamp(0.0, 1.0);
                    self.speed = (speed_pct / 100.0).clamp(0.1, 4.0);
                    self.persist();
                }
            });

        ui.add_space(16.0);

        // --- status ---------------------------------------------------------""",
    "modifier card",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
