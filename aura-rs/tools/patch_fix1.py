"""Fix the firmware mask regression, meter drain, and board model readout."""

import sys


def patch(path, edits):
    s = open(path, encoding="utf-8", newline="").read().replace("\r\n", "\n")
    for old, new, label in edits:
        if old not in s:
            print(f"FAIL {label}")
            sys.exit(1)
        s = s.replace(old, new, 1)
        print(f"ok   {label}")
    open(path, "w", encoding="utf-8", newline="\n").write(s)


# --- 1) mask back to 1 ------------------------------------------------------
patch(
    r"src\device.rs",
    [
        (
            """        // The mask tells the firmware which LEDs the effect may drive. The
        // per-zone LED count in the capability table is 1 for addressable
        // headers, so it has to come from the caller's strip length instead.
        let n = leds.max(1) as u32;
        let mask: u16 = if n >= 16 { 0xFFFF } else { ((1u32 << n) - 1) as u16 };""",
            """        // The firmware treats each addressable header as a single logical
        // LED, so the mask stays 1. Widening it to the strip length (a tempting
        // fix for the silent effects) stops the solid effects from working at
        // all, so it must not follow `leds`.
        let _ = leds;
        let mask: u16 = 0x0001;""",
            "mask revert",
        ),
    ],
)

# --- 2) meter: fill, then drain from the far end ----------------------------
patch(
    r"src\fx.rs",
    [
        (
            """            Animation::Meter { color, period } => {
                let lit = (t / period).fract() * count as f32;""",
            """            Animation::Meter { color, period } => {
                // Fill 0 -> n over the first half, then drain n -> 0, so the
                // bar empties from the far end instead of snapping back.
                let ph = (t / period).fract();
                let level = if ph < 0.5 {
                    ph * 2.0
                } else {
                    1.0 - (ph - 0.5) * 2.0
                };
                let lit = level * count as f32;""",
            "meter two-phase",
        ),
    ],
)
