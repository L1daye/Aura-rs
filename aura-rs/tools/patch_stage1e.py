import re
import sys

p = r"src\cli.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")


def sub(pattern, repl, label, flags=0):
    global s
    new, n = re.subn(pattern, repl, s, count=1, flags=flags)
    if n != 1:
        print(f"FAIL {label}")
        sys.exit(1)
    s = new
    print(f"ok   {label}")


sub(r"use crate::\{device, fx, hid, proto\};", "use crate::{device, ffi, fx, hid, proto};", "import ffi")

sub(
    r'    println!\("aura-rs daemon starting \(fps=\{fps\}\), Ctrl\+C to stop"\);\n'
    r"    let frame_time = Duration::from_millis\(1000 / fps\.max\(1\)\);\n"
    r"    let start = Instant::now\(\);\n",
    '    println!("aura-rs daemon starting (fps={fps}), Ctrl+C to stop");\n'
    "    unsafe { ffi::timeBeginPeriod(1) };\n"
    "    let frame_time = Duration::from_micros(1_000_000 / fps.max(1));\n"
    "    let start = Instant::now();\n"
    "    let mut next_frame = Instant::now();\n",
    "daemon timing setup",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
