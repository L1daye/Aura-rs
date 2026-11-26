"""Seamless wrap for chase/radar, and 60 fps defaults."""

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
    r"src\fx.rs",
    [
        # ring-distance helper
        (
            r"impl Animation \{",
            """/// Distance between two positions on a ring of `n` steps, so a pattern that
/// runs off one end continues into the other instead of jumping.
fn ring_dist(a: f32, b: f32, n: f32) -> f32 {
    let d = (a - b).abs();
    d.min((n - d).abs())
}

impl Animation {""",
            "ring_dist helper",
        ),
        # chase: fractional head on a ring
        (
            r"""            Animation::Chase \{ color, speed, tail \} => \{
                let head = \(\(t \* speed\) as usize\) % count;
                \(0\.\.count\)
                    \.map\(\|i\| \{
                        let dist = \(head \+ count - i\) % count;
                        if dist < \*tail \{
                            color\.scale\(1\.0 - dist as f32 / \*tail as f32\)
                        \} else \{
                            Rgb::new\(0, 0, 0\)
                        \}
                    \}\)
                    \.collect\(\)
            \}""",
            """            Animation::Chase { color, speed, tail } => {
                let span = count as f32;
                let head = (t * speed).rem_euclid(span);
                (0..count)
                    .map(|i| {
                        let d = ring_dist(i as f32, head, span);
                        if d < *tail as f32 {
                            color.scale(1.0 - d / *tail as f32)
                        } else {
                            Rgb::new(0, 0, 0)
                        }
                    })
                    .collect()
            }""",
            "chase ring",
        ),
        # radar: ring distance keeps the band continuous across the wrap
        (
            r"""                let span = count as f32;
                let pos = \(t \* cycles_per_sec\)\.rem_euclid\(1\.0\) \* span;
                \(0\.\.count\)
                    \.map\(\|i\| \{
                        let d = i as f32 - pos;
                        color\.scale\(\(-\(d \* d\) / 1\.8\)\.exp\(\)\)
                    \}\)
                    \.collect\(\)""",
            """                let span = count as f32;
                let pos = (t * cycles_per_sec).rem_euclid(1.0) * span;
                (0..count)
                    .map(|i| {
                        let d = ring_dist(i as f32, pos, span);
                        color.scale((-(d * d) / 1.8).exp())
                    })
                    .collect()""",
            "radar ring",
        ),
    ],
)

patch(
    r"src\gui.rs",
    [("const FPS: u64 = 30;", "const FPS: u64 = 60;", "gui fps")],
)

patch(
    r"src\cli.rs",
    [
        (r"fn run_daemon\(fps: u64\)", "fn run_daemon(fps: u64)", "daemon sig"),
        (
            r"""    Daemon \{
        #\[arg\(long, default_value_t = 30\)\]
        fps: u64,
    \},""",
            """    Daemon {
        #[arg(long, default_value_t = 60)]
        fps: u64,
    },""",
            "daemon default fps",
        ),
        (
            r"""        #\[arg\(long, default_value_t = 30\)\]
        fps: u64,
    \},
    /// List the effect and animation names""",
            """        #[arg(long, default_value_t = 60)]
        fps: u64,
    },
    /// List the effect and animation names""",
            "demo default fps",
        ),
    ],
)
