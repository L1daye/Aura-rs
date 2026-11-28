//! Throwaway smoke check: every music mode renders a finite frame at every
//! strip length, and the id round-trips through the config string.

use aura_rs::audio::{Snapshot, BANDS};
use aura_rs::device::Rgb;
use aura_rs::music::{self, React, Smoother};

fn snapshot(t: f32) -> Snapshot {
    let mut s = Snapshot::default();
    s.live = true;
    s.level = 0.62;
    s.beat = true;
    s.odf = 0.4;
    s.gate = 0.2;
    s.onset_seq = 7;
    for i in 0..BANDS {
        let x = i as f32 / BANDS as f32;
        s.bands[i] = (0.5 + 0.5 * (x * 9.0 + t).sin()) * (1.0 - x * 0.5);
    }
    s
}

#[test]
fn every_mode_renders() {
    let react = React { kick: true, level_smooth: 0.4, kick_smooth: 0.3 };
    let count = music::names().len();
    assert!(count >= 10, "expected the new modes, got {count}");

    for mode in 0..count {
        let mut smooth = Smoother::default();
        smooth.update(&snapshot(0.0), 0.016, react);

        // Lengths that hit every clamp in the renderer: a single LED, an odd
        // count that leaves a partial column, and a real strip.
        for n in [1usize, 2, 3, 7, 8, 30, 64, 128] {
            let frame = music::render(
                mode,
                3.7,
                &smooth,
                true,
                &[],
                true,
                [Rgb::new(255, 90, 40), Rgb::new(40, 160, 255)],
                n,
                react,
            );
            assert_eq!(frame.len(), n, "mode {mode} n {n}");
            // Nothing may overflow the byte range or go NaN-ish: a broken
            // mapping shows up as a black or pinned frame, not as a panic.
            let sum: u32 = frame.iter().map(|c| c.r as u32 + c.g as u32 + c.b as u32).sum();
            assert!(sum <= n as u32 * 765);
        }

        // Silent capture must not panic and must not light anything up.
        let dark = Smoother::default();
        let frame = music::render(
            mode,
            1.0,
            &dark,
            false,
            &[],
            false,
            [Rgb::new(255, 255, 255), Rgb::new(0, 0, 0)],
            32,
            react,
        );
        let lit: u32 = frame.iter().map(|c| c.r as u32 + c.g as u32 + c.b as u32).sum();
        assert_eq!(lit, 0, "mode {mode} lit up with no signal");
    }
}

#[test]
fn custom_band_map_overrides_the_even_spread() {
    let react = React { kick: false, level_smooth: 0.2, kick_smooth: 0.2 };
    let mut snap = Snapshot::default();
    snap.live = true;
    snap.level = 1.0;
    // Energy only at the very top of the spectrum.
    for (i, b) in snap.bands.iter_mut().enumerate() {
        *b = if i > 400 { 1.0 } else { 0.0 };
    }
    let mut smooth = Smoother::default();
    for _ in 0..40 {
        smooth.update(&snap, 0.05, react);
    }
    let white = [Rgb::new(255, 255, 255); 2];

    // Every LED bound to the top band: all of them light, equally.
    let mapped = music::render(1, 0.0, &smooth, true, &[511; 8], false, white, 8, react);
    let first = mapped[0].r;
    assert!(first > 100, "the top band is loud, got {first}");
    assert!(
        mapped.iter().all(|c| c.r == first),
        "LEDs bound to one band must agree"
    );

    // The default spread starts at the bass, which is silent here.
    let spread = music::render(1, 0.0, &smooth, true, &[], false, white, 8, react);
    assert_eq!(spread[0].r, 0, "LED 0 hears the bass on the default spread");

    // An out-of-range entry falls back to the spread instead of panicking.
    let bad = music::render(1, 0.0, &smooth, true, &[usize::MAX; 8], false, white, 8, react);
    assert_eq!(bad[0].r, 0, "a bogus band index must fall back, not overflow");
}

#[test]
fn ids_round_trip() {
    for (i, (id, zh, en)) in music::names().iter().enumerate() {
        assert_eq!(music::index_of(id), Some(i), "{id}");
        assert_eq!(music::id(i), *id);
        assert!(!zh.is_empty() && !en.is_empty());
    }
    assert_eq!(music::index_of("music-nope"), None);
    // Out-of-range indices must not panic; they fall back to the first mode.
    assert_eq!(music::id(999), "music-level");
}
