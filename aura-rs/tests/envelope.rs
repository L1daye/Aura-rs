//! The follow-animation trace must scroll at wall-clock speed.
//!
//! egui repaints on every input event, so the frame loop runs far more often
//! while the mouse is moving than the configured frame rate. Sampling once per
//! call made the trace scroll at mouse speed — these tests pin the sample rate
//! to time instead.

use aura_rs::audio::Snapshot;
use aura_rs::gui::env_due;
use aura_rs::music::{React, Smoother};
use std::time::{Duration, Instant};

#[test]
fn smoothing_composes_over_time() {
    // Ten short updates must land where one long update does. The integrator
    // has to be call-count agnostic, because the frame loop runs at whatever
    // rate the window manager and the input events dictate.
    let react = React { kick: false, level_smooth: 0.5, kick_smooth: 0.5 };
    let mut snap = Snapshot::default();
    snap.live = true;
    snap.level = 0.8;

    let mut once = Smoother::default();
    once.update(&snap, 1.0, react);

    let mut many = Smoother::default();
    for _ in 0..10 {
        many.update(&snap, 0.1, react);
    }

    let a = once.level_for(react);
    let b = many.level_for(react);
    assert!((a - b).abs() < 0.01, "{a} vs {b}");
}

#[test]
fn pulse_decay_composes_over_time() {
    // A 1 ms floor on the time step made the hit cooldown drain several times
    // too fast above 1 kHz, so the trace showed more peaks with the mouse
    // moving. Decaying in one step and in 2500 steps must agree.
    let react = React { kick: true, level_smooth: 0.5, kick_smooth: 0.5 };
    let mut snap = Snapshot::default();
    snap.live = true;
    snap.level = 0.8;
    snap.odf = 0.6;
    snap.gate = 0.2;
    snap.onset_seq = 1;

    let mut fired = Smoother::default();
    fired.update(&snap, 0.016, react);
    assert!(fired.pulse() > 0.0, "the first hit has to fire");

    let mut coarse = fired;
    coarse.update(&snap, 0.25, react);

    let mut fine = fired;
    for _ in 0..2500 {
        fine.update(&snap, 0.0001, react);
    }

    let diff = (coarse.pulse() - fine.pulse()).abs();
    assert!(diff < 0.02, "{} vs {}", coarse.pulse(), fine.pulse());
}

#[test]
fn sample_rate_ignores_the_call_rate() {
    let step = Duration::from_millis(8); // 125 Hz
    let expected = 125.0;
    for calls_per_sec in [30u32, 60, 120, 240, 1000, 5000, 20000] {
        let start = Instant::now();
        let mut next = start;
        let mut pushed = 0usize;
        for i in 1..=calls_per_sec {
            let now = start + Duration::from_secs_f32(i as f32 / calls_per_sec as f32);
            pushed += env_due(&mut next, now, step);
        }
        let diff = (pushed as f32 - expected).abs();
        assert!(
            diff <= 1.0,
            "{calls_per_sec} calls/s pushed {pushed} samples in one second, wanted {expected}"
        );
    }
}

#[test]
fn a_stall_does_not_dump_a_burst() {
    // The window was minimised for ten seconds: the deadline is far behind.
    let step = Duration::from_millis(8);
    let start = Instant::now();
    let mut next = start;
    let due = env_due(&mut next, start + Duration::from_secs(10), step);
    assert!(due <= 8, "a 10 s stall released {due} samples");

    // And it recovers to the normal cadence immediately afterwards.
    let mut pushed = 0;
    let mut t = start + Duration::from_secs(10);
    for _ in 0..125 {
        t += step;
        pushed += env_due(&mut next, t, step);
    }
    assert!((pushed as i64 - 125).abs() <= 1, "recovered to {pushed} samples/s");
}

#[test]
fn a_zero_step_cannot_hang() {
    let start = Instant::now();
    let mut next = start;
    // Bounded loop: a bogus frame rate must not freeze the window.
    assert!(env_due(&mut next, start, Duration::ZERO) <= 8);
}
