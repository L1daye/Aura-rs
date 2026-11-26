"""Colour card: show and edit whichever colour is active."""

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


rep(
    "    /// The colour the picker is editing.",
    """    /// Effects that take two colours.
    fn two_color(&self) -> bool {
        matches!(self.pick, Pick::Anim(i) if matches!(
            Animation::names()[i].0,
            "dual" | "collide" | "wave" | "aurora" | "comet" | "breathe-gradient"
        ))
    }

    fn select_alt(&mut self, alt: bool) {
        if self.editing_alt == alt {
            return;
        }
        self.editing_alt = alt;
        let c = self.active_color();
        self.set_color(c);
    }

    /// The colour the picker is editing.""",
    "two_color helpers",
)

rep(
    """                            let col = Color32::from_rgb(
                                self.color.r,
                                self.color.g,
                                self.color.b,
                            );""",
    """                            let shown = self.active_color();
                            let col = Color32::from_rgb(shown.r, shown.g, shown.b);""",
    "chip colour",
)

rep(
    """                ui.horizontal(|ui| {
                    ui.label(RichText::new("颜色").size(13.0).color(TEXT2));
                    if !self.uses_color() {""",
    """                ui.horizontal(|ui| {
                    ui.label(RichText::new("颜色").size(13.0).color(TEXT2));
                    if self.two_color() {
                        ui.add_space(12.0);
                        if segmented(ui, "主色", !self.editing_alt) {
                            self.select_alt(false);
                        }
                        ui.add_space(2.0);
                        if segmented(ui, "副色", self.editing_alt) {
                            self.select_alt(true);
                        }
                    }
                    if !self.uses_color() {""",
    "colour toggle",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")