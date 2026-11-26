"""Move scroll-to-selection inside the ScrollArea closure, where it applies."""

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


# remove the post-closure attempt
sub_once(
    r"""        if !self\.scrolled \{
            if let Some\(rect\) = selected_rect \{
                ui\.scroll_to_rect\(rect, Some\(Align::Center\)\);
            \}
            self\.scrolled = true;
        \}
""",
    "",
    "drop outer scroll",
)

# scroll from inside the scroll area, after the rows are laid out
sub_once(
    r"""                for \(i, \(id, _\)\) in fws\.iter\(\)\.enumerate\(\) \{
                    let \(hit, rect\) = row\(ui, fw_label\(id\), self\.pick == Pick::Fw\(i\)\);
                    if hit \{
                        pick = Some\(Pick::Fw\(i\)\);
                    \}
                    if self\.pick == Pick::Fw\(i\) \{
                        selected_rect = Some\(rect\);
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
                }

                // Bring the current selection into view once, on first show.
                if !self.scrolled {
                    if let Some(rect) = selected_rect {
                        ui.scroll_to_rect(rect, Some(Align::Center));
                        self.scrolled = true;
                    }
                }""",
    "scroll inside",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
