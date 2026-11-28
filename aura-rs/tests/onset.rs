//! The three onset functions must be interchangeable: same gate, same sliders.
//!
//! Everything here is a synthetic spectrum, so the numbers are not musical —
//! what is being checked is the *shape* of the response: which detector sees
//! which event, and whether they land in a range one gate can serve.

use aura_rs::audio::{onset, BANDS};

/// A flat spectrum, then a bump over `range` bins.
fn spectra(range: std::ops::Range<usize>, height: f32) -> (Vec<f32>, Vec<f32>) {
    let prev = vec![0.0f32; BANDS];
    let mut now = vec![0.0f32; BANDS];
    for i in range {
        now[i] = height;
    }
    (prev, now)
}

#[test]
fn kick_trips_every_detector() {
    let (prev, now) = spectra(4..24, 1.0);
    for kind in 0..3 {
        let v = onset(kind, &prev, &now, 0.0, 0.30);
        assert!(v > 0.0, "detector {kind} missed a kick");
    }
}

#[test]
fn low_band_ignores_cymbals() {
    let (prev, now) = spectra(300..380, 1.0);
    let kick_band = onset(2, &prev, &now, 0.0, 0.30);
    let superflux = onset(0, &prev, &now, 0.0, 0.30);
    assert!(superflux > 0.01, "SuperFlux should hear a cymbal, got {superflux}");
    assert!(
        kick_band < 1e-6,
        "the low-band detector must be deaf above ~1.2 kHz, got {kick_band}"
    );
}

#[test]
fn energy_is_frequency_blind() {
    let (prev, now) = spectra(4..24, 1.0);
    let low = onset(1, &prev, &now, 0.10, 0.40);
    let (prev2, now2) = spectra(300..380, 1.0);
    let high = onset(1, &prev2, &now2, 0.10, 0.40);
    assert!((low - high).abs() < 1e-6, "energy must not care where the rise is");
}

#[test]
fn scale_is_comparable_across_detectors() {
    // A hit that rises across the whole spectrum: all three should land in the
    // same order of magnitude, or one gate setting cannot serve them all.
    let (prev, now) = spectra(0..BANDS, 1.0);
    let values: Vec<f32> = (0..3).map(|k| onset(k, &prev, &now, 0.0, 0.30)).collect();
    for (kind, v) in values.iter().enumerate() {
        assert!(
            (0.01..=2.0).contains(v),
            "detector {kind} out of the shared gate's range: {v}"
        );
    }
    let lo = values.iter().cloned().fold(f32::MAX, f32::min);
    let hi = values.iter().cloned().fold(0.0f32, f32::max);
    assert!(hi / lo < 40.0, "detectors differ by {:.0}x, too far apart", hi / lo);
}

#[test]
fn a_flat_spectrum_is_silent() {
    let prev = vec![0.5f32; BANDS];
    let now = vec![0.5f32; BANDS];
    for kind in 0..3 {
        assert_eq!(onset(kind, &prev, &now, 0.2, 0.2), 0.0, "detector {kind}");
    }
    // A decay is not an onset either: only rises count.
    let louder = vec![0.9f32; BANDS];
    for kind in 0..3 {
        assert_eq!(onset(kind, &louder, &now, 0.8, 0.2), 0.0, "detector {kind}");
    }
}
