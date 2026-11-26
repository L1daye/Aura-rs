"""Ship only firmware effects that are known to work, and make the frame
scheduler actually hit the requested rate."""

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


# 1) only the verified effects stay in the list
patch(
    r"src\proto.rs",
    [
        (
            r"""            \("flashing", Effect::Flashing\),
            \("spectrum-cycle", Effect::SpectrumCycle\),
            \("rainbow", Effect::Rainbow\),
            \("rainbow-breathing", Effect::SpectrumCycleBreathing\),
            \("chase-fade", Effect::ChaseFade\),
            \("spectrum-cycle-chase-fade", Effect::SpectrumCycleChaseFade\),
            \("chase", Effect::Chase\),
            \("spectrum-cycle-chase", Effect::SpectrumCycleChase\),
            \("wave", Effect::SpectrumCycleWave\),
            \("rainbow-pulse", Effect::ChaseRainbowPulse\),
            \("random-flicker", Effect::RandomFlicker\),
            \("wave-propagation", Effect::WavePropagation\),
            \("red-pulse", Effect::RedPulse\),""",
            """            ("spectrum-cycle", Effect::SpectrumCycle),
            ("rainbow", Effect::Rainbow),
            ("rainbow-breathing", Effect::SpectrumCycleBreathing),
            ("wave", Effect::SpectrumCycleWave),
            ("random-flicker", Effect::RandomFlicker),""",
            "prune to verified effects",
        ),
    ],
)

# 2) 1 ms timer resolution so sleep() lands where it should
patch(
    r"src\ffi.rs",
    [
        (
            r'#\[link\(name = "kernel32"\)\]',
            """#[link(name = "winmm")]
extern "system" {
    /// Raise the system timer resolution; without this `Sleep(16)` overshoots
    /// to the default 15.6 ms tick and 60 fps silently becomes ~45 fps.
    pub fn timeBeginPeriod(period: u32) -> u32;
}

#[link(name = "kernel32")]""",
            "timeBeginPeriod",
        ),
    ],
)

# 3) deadline scheduler in the daemon
patch(
    r"src\cli.rs",
    [
        (
            r"""    println!\("aura-rs daemon starting \(fps=\{fps\}\), Ctrl\+C to stop"\);
    let frame_time = Duration::from_millis\(1000 / fps\.max\(1\)\);""",
            """    println!("aura-rs daemon starting (fps={fps}), Ctrl+C to stop");
    unsafe { ffi::timeBeginPeriod(1) };
    let frame_time = Duration::from_micros(1_000_000 / fps.max(1));
    let mut next_frame = Instant::now();""",
            "daemon timer",
        ),
        (
            r"""        std::thread::sleep\(frame_time\);
    \}
\}

// ---""",
            """        next_frame += frame_time;
        let now = Instant::now();
        if next_frame > now {
            std::thread::sleep(next_frame - now);
        } else {
            next_frame = now;
        }
    }
}

// ---""",
            "daemon scheduler",
        ),
    ],
)
