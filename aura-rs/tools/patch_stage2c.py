"""Stage 2a (GUI), part 2: persist modifiers, zone picker, slider width."""

import re
import sys

p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")


def sub(pattern, repl, label, flags=re.S):
    global s
    new, n = re.subn(pattern, repl, s, count=1, flags=flags)
    if n != 1:
        print(f"FAIL {label}")
        sys.exit(1)
    s = new
    print(f"ok   {label}")


sub(
    r"""            color: Some\(format!\(\n                "\{:\02x\}\{:\02x\}\{:\02x\}",\n                self\.color\.r, self\.color\.g, self\.color\.b\n            \)\),
        \};""",
    """            color: Some(format!(
                "{:02x}{:02x}{:02x}",
                self.color.r, self.color.g, self.color.b
            )),
            saturation: Some(self.sat),
            brightness: Some(self.bright),
            speed: Some(self.speed),
        };""",
    "persist",
)

sub(
    r"    Direct \{ ctl: AuraController, zone_idx: usize, direct_ch: u8 \},",
    "    Direct { ctl: AuraController, direct_ch: u8 },",
    "Link variant",
)
sub(
    r"            Ok\(\(ctl, zone_idx, direct_ch\)\) => Link::Direct \{ ctl, zone_idx, direct_ch \},",
    "            Ok((ctl, _, direct_ch)) => Link::Direct { ctl, direct_ch },",
    "Link init",
)
sub(
    r"        if let Link::Direct \{ ctl, zone_idx, \.\. \} = &self\.link \{",
    "        if let Link::Direct { ctl, .. } = &self.link {\n            let zone_idx = self.zone_idx;",
    "logic destructure",
)
sub(
    r"\(ctl\.zones\.get\(\*zone_idx\)\.cloned\(\), Effect::all\(\)\.get\(i\)\)",
    "(ctl.zones.get(zone_idx).cloned(), Effect::all().get(i))",
    "logic firmware zone",
)
sub(
    r"                if let Some\(z\) = ctl\.zones\.get\(\*zone_idx\)\.cloned\(\) \{\n                    let frame = self\.frame_colors\(\);",
    "                if let Some(z) = ctl.zones.get(zone_idx).cloned() {\n                    let frame = self.frame_colors();",
    "logic stream zone",
)

sub(
    r"""        kv\(ui, "分区", &format!\("\{\}", self\.zone_idx\)\);""",
    """        let count = match &self.link {
            Link::Direct { ctl, .. } => ctl.zones.len(),
            Link::ConfigOnly(_) => 4,
        };
        if zone_picker(ui, &mut self.zone_idx, count) {
            self.fw_sent = None;
            self.persist();
        }""",
    "zone picker call",
)

sub(
    r"fn kv\(ui: &mut egui::Ui, key: &str, val: &str\) \{",
    """/// Row of small buttons for choosing the zone.
fn zone_picker(ui: &mut egui::Ui, current: &mut usize, count: usize) -> bool {
    let mut changed = false;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        "分区",
        FontId::proportional(12.0),
        MUTED,
    );
    let shown = count.clamp(1, 6);
    let mut x = rect.right() - shown as f32 * 28.0 + 4.0;
    for z in 0..shown {
        let cell = Rect::from_min_size(egui::pos2(x, rect.center().y - 11.0), Vec2::new(24.0, 22.0));
        let resp = ui.interact(cell, ui.id().with(("zone", z)), Sense::click());
        let active = *current == z;
        let fill = if active {
            RAISED
        } else if resp.hovered() {
            Color32::from_white_alpha(8)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(cell, CornerRadius::same(6), fill);
        if active {
            ui.painter().rect_stroke(
                cell,
                CornerRadius::same(6),
                Stroke::new(1.0, ACCENT),
                egui::StrokeKind::Inside,
            );
        }
        ui.painter().text(
            cell.center(),
            egui::Align2::CENTER_CENTER,
            format!("{z}"),
            FontId::monospace(11.0),
            if active { TEXT } else { MUTED },
        );
        if resp.clicked() && !active {
            *current = z;
            changed = true;
        }
        x += 28.0;
    }
    changed
}

fn kv(ui: &mut egui::Ui, key: &str, val: &str) {""",
    "zone_picker widget",
)

sub(
    r"fn channel\(ui: &mut egui::Ui, label: &str, value: &mut f32, max: f32, tint: Color32\) -> bool \{",
    "fn channel(ui: &mut egui::Ui, label: &str, value: &mut f32, max: f32, tint: Color32) -> bool {\n    channel_w(ui, label, value, max, tint, 18.0, true)\n}\n\nfn channel_w(\n    ui: &mut egui::Ui,\n    label: &str,\n    value: &mut f32,\n    max: f32,\n    tint: Color32,\n    label_w: f32,\n    mono: bool,\n) -> bool {",
    "channel_w",
)
sub(
    r"""        let \(lab, _\) = ui\.allocate_exact_size\(Vec2::new\(18\.0, 22\.0\), Sense::hover\(\)\);\n        ui\.painter\(\)\.text\(\n            lab\.left_center\(\),\n            egui::Align2::LEFT_CENTER,\n            label,\n            FontId::monospace\(11\.0\),\n            MUTED,\n        \);""",
    """        let (lab, _) = ui.allocate_exact_size(Vec2::new(label_w, 22.0), Sense::hover());
        let font = if mono {
            FontId::monospace(11.0)
        } else {
            FontId::proportional(11.0)
        };
        ui.painter()
            .text(lab.left_center(), egui::Align2::LEFT_CENTER, label, font, MUTED);""",
    "channel label width",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")