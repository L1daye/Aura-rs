//! WASAPI loopback capture: whatever the machine is currently playing.
//!
//! The Aura controller has no audio input, so "music" lighting has to come from
//! the machine itself. Loopback on the default render endpoint gives exactly
//! that — no microphone, works with headphones.
//!
//! The COM plumbing is left to the `wasapi` crate: a hand-rolled version of the
//! same calls kept coming back `E_NOINTERFACE` even for `IUnknown`, which is a
//! property of the binding, not of the endpoint.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use wasapi::{
    initialize_mta, AudioClient, DeviceCollection, DeviceEnumerator, Direction, SampleType,
    StreamMode, WaveFormat,
};

/// One analysis window, updated by the capture thread and read by the GUI.
pub const BANDS: usize = 512;
/// Analyse every second window: 24 Hz is plenty for lighting and halves the
/// Goertzel cost.
// Analyse every second window. Measuring every window halves the frame-to-frame
// difference, which collapses the onset-function scale and with it the gate —
// that made the strip fire on noise. The extra ~21 ms of latency is the price.
const ANALYSE_EVERY: u32 = 2;
/// Centre frequency of each band, log-spaced 40 Hz .. 12 kHz.
pub fn band_hz(i: usize) -> f32 {
    let n = (BANDS - 1) as f32;
    40.0 * (12_000.0f32 / 40.0).powf(i as f32 / n)
}

/// Band index nearest to hz, for axis ticks.
pub fn band_index_of(hz: f32) -> usize {
    let n = (BANDS - 1) as f32;
    let t = (hz / 40.0).ln() / (12_000.0f32 / 40.0).ln();
    (t * n).round().clamp(0.0, n) as usize
}
const WINDOW: usize = 1024;
const RATE: usize = 48_000;
const CHANNELS: usize = 2;


#[derive(Clone, Copy, Debug)]
pub struct Snapshot {
    /// 0.0–1.0, already smoothed for display.
    pub level: f32,
    /// One 0.0–1.0 value per band, low to high.
    pub bands: [f32; BANDS],
    /// True on the frame a new peak was detected.
    pub beat: bool,
    /// SuperFlux onset strength of the latest analysis window.
    pub odf: f32,
    /// The value odf had to beat this frame (adaptive).
    pub gate: f32,
    /// Monotonic onset counter: the display fires once per increment, so its
    /// frame rate cannot turn one hit into several.
    pub onset_seq: u64,
    /// False until the first buffer arrives.
    pub live: bool,
    /// Packets and samples seen, for diagnosing a silent capture.
    pub packets: u64,
    pub samples: u64,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot {
            level: 0.0,
            bands: [0.0; BANDS],
            beat: false,
            odf: 0.0,
            gate: 0.0,
            onset_seq: 0,
            live: false,
            packets: 0,
            samples: 0,
        }
    }
}

static SNAPSHOT: OnceLock<Mutex<Snapshot>> = OnceLock::new();
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Onset detector tuning 0..1 each, set by the UI, read by the capture thread.
/// The ratio scales the gate against the recent average of the onset function;
/// the floor is the fixed part that no quiet passage can slip under.
static SENS_RATIO: AtomicU32 = AtomicU32::new(0.5f32.to_bits());
static SENS_FLOOR: AtomicU32 = AtomicU32::new(0.5f32.to_bits());

pub fn set_sensitivity(ratio: f32, floor: f32) {
    SENS_RATIO.store(ratio.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    SENS_FLOOR.store(floor.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

fn sensitivity_ratio() -> f32 {
    f32::from_bits(SENS_RATIO.load(Ordering::Relaxed))
}

fn sensitivity_floor() -> f32 {
    f32::from_bits(SENS_FLOOR.load(Ordering::Relaxed))
}

/// Which onset function the capture thread runs.
///
/// All three report on roughly the same 0..1 scale, so the adaptive gate below
/// keeps its meaning when the user switches — the sliders stay calibrated
/// instead of having to be retuned per detector.
static DETECTOR: AtomicU32 = AtomicU32::new(0);

pub fn set_detector(kind: u8) {
    DETECTOR.store(kind.min(2) as u32, Ordering::Relaxed);
}

fn detector() -> u32 {
    DETECTOR.load(Ordering::Relaxed).min(2)
}

/// Bands the low-band detector listens to: 40 Hz .. ~1.2 kHz, which is where a
/// kick, a bass line and a floor tom live.
const LOW_BANDS: usize = 64;
static STARTED: AtomicBool = AtomicBool::new(false);
static FAILURE: OnceLock<Mutex<Option<String>>> = OnceLock::new();
/// Friendly name of the endpoint the user pinned, if any.
static TARGET: OnceLock<Mutex<Option<String>>> = OnceLock::new();
/// Friendly name actually being captured.
static ACTIVE: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn target() -> &'static Mutex<Option<String>> {
    TARGET.get_or_init(|| Mutex::new(None))
}

fn active() -> &'static Mutex<Option<String>> {
    ACTIVE.get_or_init(|| Mutex::new(None))
}

/// Every render endpoint Windows will show us, by friendly name.
pub fn endpoints() -> Vec<String> {
    let mut out = Vec::new();
    let _ = initialize_mta();
    let Ok(enumerator) = DeviceEnumerator::new() else {
        return out;
    };
    if let Ok(collection) = enumerator.get_device_collection(Direction::Render) {
        if let Ok(count) = collection.get_nbr_devices() {
            for i in 0..count {
                if let Ok(device) = collection.get_device_at_index(i) {
                    if let Ok(name) = device.get_friendlyname() {
                        out.push(name);
                    }
                }
            }
        }
    }
    out
}

/// Pin capture to one endpoint (empty string means "follow the system default").
pub fn set_target(name: Option<String>) {
    *target().lock().unwrap() = name;
    if running() {
        stop();
        start();
    }
}

/// What is actually being captured right now.
pub fn active_name() -> Option<String> {
    active().lock().unwrap().clone()
}

fn snapshot() -> &'static Mutex<Snapshot> {
    SNAPSHOT.get_or_init(|| Mutex::new(Snapshot::default()))
}

fn failure() -> &'static Mutex<Option<String>> {
    FAILURE.get_or_init(|| Mutex::new(None))
}

/// Latest analysis, or the default while nothing has been captured yet.
pub fn current() -> Snapshot {
    *snapshot().lock().unwrap()
}

/// Why capture is not running, if it failed.
pub fn last_error() -> Option<String> {
    failure().lock().unwrap().clone()
}

pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// Start capturing, unless it is already running or already failed.
///
/// A failed start is not retried automatically: the failure is shown to the
/// user, and switching the effect away and back clears it.
pub fn start() {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    RUNNING.store(true, Ordering::SeqCst);
    *failure().lock().unwrap() = None;
    std::thread::spawn(|| {
        if let Err(e) = capture_loop() {
            *failure().lock().unwrap() = Some(e);
            RUNNING.store(false, Ordering::SeqCst);
        }
    });
}

/// Ask the capture thread to stop.
pub fn stop() {
    RUNNING.store(false, Ordering::SeqCst);
    STARTED.store(false, Ordering::SeqCst);
    *active().lock().unwrap() = None;
    *snapshot().lock().unwrap() = Snapshot::default();
}

fn capture_loop() -> Result<(), String> {
    let _ = initialize_mta();
    // A pinned endpoint wins: with a virtual mixer such as VoiceMeeter the
    // default device is often not the one the music is routed into.
    let wanted = target().lock().unwrap().clone().filter(|n| !n.is_empty());
    let mut picked = None;
    if let Some(name) = wanted.as_deref() {
        if let Ok(enumerator) = DeviceEnumerator::new() {
            if let Ok(collection) = enumerator.get_device_collection(Direction::Render) {
                if let Ok(count) = collection.get_nbr_devices() {
                    for i in 0..count {
                        if let Ok(d) = collection.get_device_at_index(i) {
                            if d.get_friendlyname().map(|n| n == name).unwrap_or(false) {
                                picked = Some(d);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    let device = match picked {
        Some(d) => d,
        None => DeviceEnumerator::new()
            .map_err(|e| format!("no device enumerator: {e}"))?
            .get_default_device(Direction::Render)
            .map_err(|e| format!("no default output device: {e}"))?,
    };
    *active().lock().unwrap() = device.get_friendlyname().ok();

    let mut client: AudioClient = device
        .get_iaudioclient()
        .map_err(|e| format!("no audio client: {e}"))?;

    // Ask for one fixed format and let the engine convert into it, so the
    // decode path never has to deal with whatever the mix format happens to be.
    let format = WaveFormat::new(32, 32, SampleType::Float, RATE as usize, CHANNELS as usize, None);
    let (_, min_period) = client
        .get_device_period()
        .map_err(|e| format!("no device period: {e}"))?;

    // The client comes from the Render device, but it must be initialised as a
    // Capture stream: that combination is what makes wasapi set the loopback flag.
    let mode = StreamMode::PollingShared {
        autoconvert: true,
        buffer_duration_hns: min_period.max(200_000),
    };
    client
        .initialize_client(&format, Direction::Capture, mode, None)
        .map_err(|e| format!("loopback init failed: {e}"))?;

    let capture = client
        .get_audiocaptureclient()
        .map_err(|e| format!("no capture client: {e}"))?;
    client
        .start_stream()
        .map_err(|e| format!("capture start failed: {e}"))?;

    let mut queue: VecDeque<u8> = VecDeque::with_capacity(1 << 16);
    let mut acc: Vec<f32> = Vec::with_capacity(WINDOW);
    let mut peak_hint = 0.0f32;
    let mut window_serial: u32 = 0;
    // Detector state: the previous log spectrum (spectral detectors) and the
    // previous loudness (energy detector), a rolling window of onset strengths
    // for the adaptive gate, and a monotonic counter the display watches so its
    // own frame rate cannot duplicate a hit.
    let mut prev_log = [0.0f32; BANDS];
    let mut prev_level = 0.0f32;
    let mut odf_hist: VecDeque<f32> = VecDeque::with_capacity(64);
    let mut was_above = false;
    // Decaying peak of the onset function: the gate must stay a meaningful
    // fraction of a real hit, or a collapsed scale lets noise fire the strip.
    let mut odf_peak = 0.0f32;
    let mut onset_seq: u64 = 0;
    let mut floor = 0.0f32;

    while RUNNING.load(Ordering::SeqCst) {
        let info = capture.read_from_device_to_deque(&mut queue);
        if info.is_err() {
            std::thread::sleep(std::time::Duration::from_millis(10));
            continue;
        }
        if queue.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(5));
            continue;
        }

        let frames = queue.len() / (4 * CHANNELS);
        {
            let mut s = snapshot().lock().unwrap();
            s.packets += 1;
            s.samples += frames as u64;
        }

        // Decode interleaved f32 stereo down to mono.
        {
            let (a, b) = queue.as_slices();
            for slice in [a, b] {
                for frame in slice.chunks_exact(4 * CHANNELS) {
                    let l = f32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]);
                    let r = f32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]);
                    acc.push((l + r) * 0.5);
                }
            }
        }
        queue.clear();

        while acc.len() >= WINDOW {
            let window: Vec<f32> = acc.drain(..WINDOW).collect();
            window_serial = window_serial.wrapping_add(1);
            if window_serial % ANALYSE_EVERY != 0 {
                continue;
            }
            let (level, bands, log_now) = analyse(&window);

            // Onset function. Three choices, all on the same 0..1 scale so the
            // adaptive gate below keeps its meaning — the sliders stay
            // calibrated instead of having to be retuned per detector.
            let odf = onset(detector(), &prev_log, &log_now, prev_level, level);
            prev_log = log_now;
            prev_level = level;

            // Adaptive gate: a hit has to stand above the recent average of the
            // onset function itself, so the same setting works on quiet and
            // loud material.
            odf_hist.push_back(odf);
            if odf_hist.len() > 48 {
                odf_hist.pop_front();
            }
            let mean = odf_hist.iter().sum::<f32>() / odf_hist.len() as f32;
            let factor = 3.0 - sensitivity_ratio() * 1.9;
            // Never let the absolute part reach zero: with no floor the gate is
            // pure mean*factor, and any collapse in the onset scale lets noise
            // fire the strip.
            // Even at the most sensitive setting the gate keeps an absolute
            // floor: the loopback has a noise floor of its own, and without this
            // silent passages fire the strip on it.
            let delta = 0.20 - sensitivity_floor() * 0.10;
            odf_peak = (odf_peak * 0.985).max(odf);
            let gate = (mean * factor + delta).max(odf_peak * 0.35);
            let above = odf > gate;
            if above && !was_above {
                onset_seq = onset_seq.wrapping_add(1);
            }
            was_above = above;
            let mut s = snapshot().lock().unwrap();
            // Light on purpose: onset detection needs the attack edge. The
            // display's own smoothing is the user's slider.
            let smoothing = 0.45;
            s.level = s.level * smoothing + level * (1.0 - smoothing);
            for (i, b) in bands.iter().enumerate() {
                s.bands[i] = s.bands[i] * smoothing + b * (1.0 - smoothing);
            }
            floor = floor * 0.995 + s.level * 0.005;
            s.odf = odf;
            s.gate = gate;
            s.onset_seq = onset_seq;
            s.beat = above && s.level > 0.02;
            peak_hint = peak_hint * 0.9 + s.level * 0.1;
            s.live = true;
        }
    }

    let _ = client.stop_stream();
    Ok(())
}

/// Onset strength for one analysis window.
///
/// `kind` 0 is SuperFlux: the sum of the rises of the log spectrum over a
/// frequency-max-filtered previous frame. The max filter is what makes it
/// robust — vibrato and noise move energy into neighbouring bins, and without
/// it every wobble looks like a new onset. Broadband, so a kick and a snare
/// both register.
///
/// `kind` 1 is the rise of the overall loudness: blind to frequency, dead
/// steady on four-to-the-floor material and busier on a legato passage.
///
/// `kind` 2 is the same flux restricted to the bottom `LOW_BANDS` bins, so only
/// a kick or a bass note can trip it.
///
/// All three land in roughly the same range, which is what lets one gate — and
/// therefore one pair of sliders — serve all of them.
pub fn onset(kind: u32, prev_log: &[f32], log_now: &[f32], prev_level: f32, level: f32) -> f32 {
    if kind == 1 {
        // 1.5, not 1.0: a loudness rise is a little smaller than the flux a
        // real hit produces, and undershooting here means the fixed part of
        // the gate swallows quiet hits that SuperFlux still catches.
        return (level - prev_level).max(0.0) * 1.5;
    }
    let n = if kind == 2 { LOW_BANDS } else { BANDS };
    let mut sum = 0.0f32;
    for i in 0..n {
        let lo = i.saturating_sub(1);
        let hi = (i + 1).min(BANDS - 1);
        let prev_max = prev_log[lo..=hi]
            .iter()
            .fold(0.0f32, |m, &v| if v > m { v } else { m });
        let d = log_now[i] - prev_max;
        if d > 0.0 {
            sum += d;
        }
    }
    // Divided by the full band count even for the low-band detector, so the
    // two report on the same scale and one gate setting serves both.
    sum / BANDS as f32
}

/// RMS level plus one Goertzel magnitude per band.
///
/// The analysis window is Hann-tapered first. With a rectangular window the
/// leakage from neighbouring frequencies makes each band jump around between
/// windows, and no amount of downstream smoothing hides that: the lights just
/// strobe in step with the noise.
/// Returns (level, per-band magnitudes for display, spectral flux).
///
/// The flux is computed from the **raw** magnitudes, before the per-frame peak
/// normalisation below. That normalisation is not a global scale — it divides
/// by this frame's own peak and then applies a power curve — so the loudest
/// band is always pinned to the same value and every band swings as the peak
/// wanders between frequencies. Measuring frame-to-frame change after that
/// step measures noise, and any onset detector built on it fires continuously.
fn analyse(window: &[f32]) -> (f32, [f32; BANDS], [f32; BANDS]) {
    let n = window.len().max(1);
    let rms = (window.iter().map(|v| v * v).sum::<f32>() / n as f32).sqrt();
    // A little headroom so a normal mix does not sit at half scale.
    let level = (rms * 3.2).clamp(0.0, 1.0);

    // Hann taper, computed once per call.
    let taper: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / (n.max(2) - 1) as f32;
            0.5 - 0.5 * (core::f32::consts::TAU * t).cos()
        })
        .collect();

    let mut bands = [0.0f32; BANDS];
    for b in 0..BANDS {
        let hz = band_hz(b);
        let coeff = 2.0 * (core::f32::consts::TAU * hz / RATE as f32).cos();
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        for (i, &x) in window.iter().enumerate() {
            let s0 = coeff * s1 - s2 + x * taper[i];
            s2 = s1;
            s1 = s0;
        }
        let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0);
        let mag = power.sqrt() / n as f32;
        bands[b] = mag;
    }

    // Log compression for the onset function, as SuperFlux does: onsets are
    // judged on a compressed scale so a quiet hit is not swamped by a loud one.
    let mut log_bands = [0.0f32; BANDS];
    for b in 0..BANDS {
        log_bands[b] = (1.0 + 1_000.0 * bands[b]).ln();
    }

    // Normalise against the loudest band of this frame and gate by overall
    // level: absolute Goertzel magnitudes depend on the mix, so a fixed scale
    // either clips loud tracks or leaves quiet ones dark.
    let peak = bands.iter().cloned().fold(0.0f32, f32::max);
    if peak > 1e-6 {
        let gate = (level * 1.8).clamp(0.0, 1.0);
        for b in bands.iter_mut() {
            *b = (*b / peak).powf(0.7) * gate;
        }
    }
    (level, bands, log_bands)
}
