"""Pass the real LED count to send_effect at every call site."""

import re
import sys


def patch(path, edits):
    s = open(path, encoding="utf-8", newline="").read().replace("\r\n", "\n")
    for pattern, repl, label in edits:
        new, n = re.subn(pattern, repl, s, count=1, flags=re.S)
        if n != 1:
            print(f"FAIL {label}")
            sys.exit(1)
        s = new
        print(f"ok   {label}")
    open(path, "w", encoding="utf-8", newline="\n").write(s)


patch(
    r"src\cli.rs",
    [
        (
            r"""            let e = Effect::from_name\(&name\)\.ok_or_else\(\|\| format!\("unknown effect '\{name\}'"\)\)\?;
            ctl\.send_effect\(&z, e, color\)\.map_err\(\|e\| e\.to_string\(\)\)\?;""",
            """            let e = Effect::from_name(&name).ok_or_else(|| format!("unknown effect '{name}'"))?;
            let n = resolve_leds(&ctl, zi, None);
            ctl.send_effect(&z, e, color, n).map_err(|e| e.to_string())?;""",
            "cli Cmd::Effect",
        ),
        (
            r"let _ = ctl_ref\.send_effect\(&z, effect, color\);",
            "let _ = ctl_ref.send_effect(&z, effect, color, leds);",
            "cli daemon",
        ),
    ],
)

patch(
    r"src\gui.rs",
    [
        (
            r"let _ = ctl\.send_effect\(&z, e, self\.color\);",
            "let _ = ctl.send_effect(&z, e, self.color, self.leds);",
            "gui logic",
        ),
    ],
)
