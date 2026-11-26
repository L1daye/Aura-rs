"""Stage 1 fixes:
1. send_effect takes the real LED count so the colour mask covers the strip
   (with mask=1 the animated firmware effects had nothing to move).
2. Prune firmware effects that cannot work here.
3. Seamless wrap for chase and radar.
4. 60 fps default.
"""

import re
import sys

# ---------------------------------------------------------------- device.rs
p = r"src\device.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")


def sub(path_state, pattern, repl, label, flags=re.S):
    new, n = re.subn(pattern, repl, path_state, count=1, flags=flags)
    if n != 1:
        print(f"FAIL {label}")
        sys.exit(1)
    print(f"ok   {label}")
    return new


s = sub(
    s,
    r"pub fn send_effect\(&self, zone: &Zone, effect: Effect, color: Rgb\) -> std::io::Result<\(\)> \{",
    "pub fn send_effect(\n        &self,\n        zone: &Zone,\n        effect: Effect,\n        color: Rgb,\n        leds: usize,\n    ) -> std::io::Result<()> {",
    "send_effect signature",
)

s = sub(
    s,
    r"""        let mask: u16 = if zone\.leds >= 16 \{
            0xFFFF
        \} else \{
            \(\(1u16 << zone\.leds\) - 1\) & 0xFFFF
        \};""",
    """        // The mask tells the firmware which LEDs the effect may drive. The
        // per-zone LED count in the capability table is 1 for addressable
        // headers, so it has to come from the caller's strip length instead.
        let n = leds.max(1) as u32;
        let mask: u16 = if n >= 16 { 0xFFFF } else { ((1u32 << n) - 1) as u16 };""",
    "mask from leds",
)
open(p, "w", encoding="utf-8", newline="\n").write(s)

# ---------------------------------------------------------------- proto.rs
p = r"src\proto.rs"
s = open(p, encoding="utf-8", newline="").read().replace("\r\n", "\n")

s = sub(
    s,
    r"""            \("music", Effect::Music\),
            \("gentle-transition", Effect::GentleTransition\),
            \("wave-propagation", Effect::WavePropagation\),
            \("wave-propagation-pause", Effect::WavePropagationPause\),
            \("red-pulse", Effect::RedPulse\),
            \("direct", Effect::Direct\),""",
    """            ("wave-propagation", Effect::WavePropagation),
            ("red-pulse", Effect::RedPulse),""",
    "prune effect list",
)
open(p, "w", encoding="utf-8", newline="\n").write(s)

print("done")
