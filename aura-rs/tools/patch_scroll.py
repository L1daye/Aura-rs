"""Scroll the rail to the selected row on first show."""

import re
import sys

p = r"src\gui.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")


def sub_once(pattern, repl, label, flags=re.S):
    global s
    new, n = re.subn(pattern, repl, s, count=1, flags=flags)
    if n != 1:
        print(f"FAIL {label}")
        sys.exit(1)
    s = new
    print(f"ok   {label}")


# row() also reports where it drew, so the list can scroll to the selection
sub_once(
    r"fn row\(ui: &mut egui::Ui, label: &str, selected: bool\) -> bool \{",
    "fn row(ui: &mut egui::Ui, label: &str, selected: bool) -> (bool, Rect) {",
    "row signature",
)
sub_once(
    r"    ui\.add_space\(2\.0\);\n    resp\.clicked\(\)\n\}",
    "    ui.add_space(2.0);\n    (resp.clicked(), rect)\n}",
    "row return",
)

# App gets a one-shot scroll flag
sub_once(
    r"    fw_sent: Option<usize>,\n    link: Link,",
    "    fw_sent: Option<usize>,\n    scrolled: bool,\n    link: Link,",
    "App.scrolled",
)
sub_once(
    r"            fw_sent: None,\n            link,",
    "            fw_sent: None,\n            scrolled: false,\n            link,",
    "App.scrolled init",
)

# list: capture the selected rect and scroll to it once
sub_once(
    r"""        let mut pick: Option<Pick> = None;
        let anims = Animation::names\(\);
        let fws = Effect::all\(\);""",
    """        let mut pick: Option<Pick> = None;
        let mut selected_rect: Option<Rect> = None;
        let anims = Animation::names();
        let fws = Effect::all();""",
    "list locals",
)
sub_once(
    r"""                for \(i, \(_, label\)\) in anims\.iter\(\)\.enumerate\(\) \{
                    if row\(ui, label, self\.pick == Pick::Anim\(i\)\) \{
                        pick = Some\(Pick::Anim\(i\)\);
                    \}
                \}""",
    """                for (i, (_, label)) in anims.iter().enumerate() {
                    let (hit, rect) = row(ui, label, self.pick == Pick::Anim(i));
                    if hit {
                        pick = Some(Pick::Anim(i));
                    }
                    if self.pick == Pick::Anim(i) {
                        selected_rect = Some(rect);
                    }
                }""",
    "anim rows",
)
sub_once(
    r"""                for \(i, \(id, _\)\) in fws\.iter\(\)\.enumerate\(\) \{
                    if row\(ui, fw_label\(id\), self\.pick == Pick::Fw\(i\)\) \{
                        pick = Some\(Pick::Fw\(i\)\);
                    \}
                \}""",
    """                for (i, (id, _)) in fws.iter().enumerate() {
                    let (hit, rect) = row(ui, fw_label(id), self.pick == Pick::Fw(i));
                    if hit {
                        pick = Some(Pick::Fw(i));
                    }
                    if self.pick == Pick::Fw(i) {
                        selected_rect = Some(rect);
                    }
                }""",
    "fw rows",
)
sub_once(
    r"""        if let Some\(p\) = pick \{
            if p != self\.pick \{""",
    """        if !self.scrolled {
            if let Some(rect) = selected_rect {
                ui.scroll_to_rect(rect, Some(Align::Center));
            }
            self.scrolled = true;
        }
        if let Some(p) = pick {
            if p != self.pick {""",
    "scroll to selection",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
