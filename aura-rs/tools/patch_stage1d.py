"""Deadline scheduling for both the demo loop and the daemon loop."""

import re
import sys

p = r"src\cli.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")


def sub(pattern, repl, label, flags=re.S):
    global s
    new, n = re.subn(pattern, repl, s, count=1, flags=flags)
    if n != 1:
        print(f"FAIL {label}")
        sys.exit(1)
    s = new
    print(f"ok   {label}")


# demo loop
sub(
    r"""            let frame_time = Duration::from_millis\(1000 / fps\.max\(1\)\);
            let start = Instant::now\(\);
            println!\("animating '\{name\}' on zone \{zi\} for \{secs\}s over \{n\} LEDs"\);
            while start\.elapsed\(\) < Duration::from_secs\(secs\) \{
                let t = start\.elapsed\(\)\.as_secs_f32\(\);
                let frame = anim\.frame\(t, n\);
                ctl\.send_direct\(&z, &frame\)\.map_err\(\|e\| e\.to_string\(\)\)\?;
                std::thread::sleep\(frame_time\);
            \}""",
    """            unsafe { ffi::timeBeginPeriod(1) };
            let frame_time = Duration::from_micros(1_000_000 / fps.max(1));
            let start = Instant::now();
            let deadline = Duration::from_secs(secs);
            let mut next_frame = Instant::now();
            println!("animating '{name}' on zone {zi} for {secs}s over {n} LEDs");
            while start.elapsed() < deadline {
                let t = start.elapsed().as_secs_f32();
                let frame = anim.frame(t, n);
                ctl.send_direct(&z, &frame).map_err(|e| e.to_string())?;
                next_frame += frame_time;
                let now = Instant::now();
                if next_frame > now {
                    std::thread::sleep(next_frame - now);
                } else {
                    next_frame = now;
                }
            }""",
    "demo loop",
)

# daemon loop tail
sub(
    r"""        std::thread::sleep\(frame_time\);
    \}
\}
""",
    """        next_frame += frame_time;
        let now = Instant::now();
        if next_frame > now {
            std::thread::sleep(next_frame - now);
        } else {
            next_frame = now;
        }
    }
}
""",
    "daemon loop",
)

open(p, "w", encoding="utf-8", newline="\n").write(s)
print("written")
