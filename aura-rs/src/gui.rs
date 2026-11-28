//! aura-gui — the control surface for the ASUS Aura HID controller.
//!
//! Design direction: a bench instrument for one ARGB channel. Neutral ink
//! surfaces, a single amber accent used only for the selection, and the only
//! saturated things on screen are the LEDs and the colour canvas.

use crate::config;
use crate::device::{AuraController, Rgb};
use crate::fx::{self, Animation};
use crate::proto::Effect;
use eframe::egui;
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Margin, Rect, RichText, Sense, Stroke,
    TextStyle, Vec2,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

// --- palettes ---------------------------------------------------------------
//
// Four surfaces tinted after Monet's palettes. Only the surfaces and the
// accent move: the three text roles stay put so contrast never depends on the
// theme. Accents are picked to stay above 4.5:1 on their own deep surface.

static LANG: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Set by the tray menu, consumed on the next frame.
static SHOW_REQUEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static QUIT_REQUEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A 32 px amber LED on the ink surface, drawn once for the notification area.
/// The mark: a case fan with a lit ARGB ring. The ring carries the colour
/// sweep (amber -> magenta -> blue), the hub is the lit centre, and the ring
/// thickens below 40 px or it disappears once downsampled.
fn fan_rgba(size: u32) -> Vec<u8> {
    const SS: u32 = 4;
    let ink = [0x0bu8, 0x0d, 0x14];
    let amber = [0xf0u8, 0xb4, 0x62];
    let blade = [0x24u8, 0x2a, 0x36];
    let magenta = [0xc9u8, 0x6b, 0xa8];
    let blue = [0x5eu8, 0xa8, 0xff];

    let hue_at = |deg: f32| -> [u8; 3] {
        let (a, p, q) = if deg < 120.0 {
            (deg / 120.0, amber, magenta)
        } else if deg < 240.0 {
            ((deg - 120.0) / 120.0, magenta, blue)
        } else {
            ((deg - 240.0) / 120.0, blue, amber)
        };
        [
            (p[0] as f32 + (q[0] as f32 - p[0] as f32) * a) as u8,
            (p[1] as f32 + (q[1] as f32 - p[1] as f32) * a) as u8,
            (p[2] as f32 + (q[2] as f32 - p[2] as f32) * a) as u8,
        ]
    };

    let f = size as f32;
    let c = f / 2.0;
    let (outer, inner) = if size <= 40 {
        (f * 0.365, f * 0.195)
    } else {
        (f * 0.335, f * 0.255)
    };
    let hub = f * 0.075;
    let bg_r = f * 0.22;

    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = px as f32 + (sx as f32 + 0.5) / SS as f32;
                    let y = py as f32 + (sy as f32 + 0.5) / SS as f32;
                    let r = bg_r.min(f / 2.0);
                    let cx = x.clamp(r, f - r);
                    let cy = y.clamp(r, f - r);
                    if (x - cx) * (x - cx) + (y - cy) * (y - cy) > r * r {
                        continue;
                    }
                    let d = ((x - c) * (x - c) + (y - c) * (y - c)).sqrt();
                    let ang = (y - c).atan2(x - c).to_degrees().rem_euclid(360.0);
                    let col = if d >= inner && d <= outer {
                        hue_at(ang)
                    } else if d <= hub {
                        amber
                    } else if d > hub && d < inner * 0.985 && ang % 120.0 < 66.0 {
                        blade
                    } else {
                        ink
                    };
                    acc[0] += col[0] as f32;
                    acc[1] += col[1] as f32;
                    acc[2] += col[2] as f32;
                    acc[3] += 255.0;
                }
            }
            let m = (SS * SS) as f32;
            let i = ((py * size + px) * 4) as usize;
            let a = acc[3] / m;
            if a > 0.0 {
                let cov = a / 255.0;
                rgba[i] = (acc[0] / m / cov).clamp(0.0, 255.0) as u8;
                rgba[i + 1] = (acc[1] / m / cov).clamp(0.0, 255.0) as u8;
                rgba[i + 2] = (acc[2] / m / cov).clamp(0.0, 255.0) as u8;
                rgba[i + 3] = a.clamp(0.0, 255.0) as u8;
            }
        }
    }
    rgba
}

/// Window/taskbar icon. eframe falls back to its own mark without this.
fn app_icon() -> egui::IconData {
    const SIZE: u32 = 64;
    egui::IconData {
        rgba: fan_rgba(SIZE),
        width: SIZE,
        height: SIZE,
    }
}

fn tray_icon_rgba(size: u32) -> Vec<u8> {
    fan_rgba(size)
}

/// Second launch signals this event instead of starting a rival instance; a
/// hidden window comes back without needing the tray menu.
fn spawn_show_listener(ctx: egui::Context) {
    std::thread::spawn(move || {
        #[link(name = "kernel32")]
        extern "system" {
            fn CreateEventW(
                sa: *mut core::ffi::c_void,
                manual: i32,
                initial: i32,
                name: *const u16,
            ) -> *mut core::ffi::c_void;
            fn WaitForSingleObject(h: *mut core::ffi::c_void, ms: u32) -> u32;
        }
        let name: Vec<u16> = "Local\\aura-rs-show\0".encode_utf16().collect();
        let ev = unsafe { CreateEventW(std::ptr::null_mut(), 0, 0, name.as_ptr()) };
        if ev.is_null() {
            return;
        }
        loop {
            unsafe { WaitForSingleObject(ev, 0xFFFF_FFFF) };
            SHOW_REQUEST.store(true, std::sync::atomic::Ordering::Relaxed);
            ctx.request_repaint();
        }
    });
}

struct Tray {
    _icon: tray_icon::TrayIcon,
}

fn build_tray(ctx: &egui::Context) -> Option<Tray> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, TrayIconBuilder};

    let menu = Menu::new();
    let show = MenuItem::new("显示窗口 / Show", true, None);
    let quit = MenuItem::new("退出 / Quit", true, None);
    menu.append(&show).ok()?;
    menu.append(&quit).ok()?;

    let rgba = tray_icon_rgba(32);
    let icon = Icon::from_rgba(rgba, 32, 32).ok()?;

    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("aura-rs")
        .with_icon(icon)
        .build()
        .ok()?;

    let show_id = show.id().clone();
    let quit_id = quit.id().clone();
    let ctx = ctx.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        if e.id == show_id {
            SHOW_REQUEST.store(true, std::sync::atomic::Ordering::Relaxed);
        } else if e.id == quit_id {
            QUIT_REQUEST.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        ctx.request_repaint();
    })));

    Some(Tray { _icon: tray })
}

/// 0 = 中文, 1 = English.
fn lang() -> u8 {
    LANG.load(std::sync::atomic::Ordering::Relaxed)
}

fn tr(zh: &'static str, en: &'static str) -> &'static str {
    if lang() == 1 {
        en
    } else {
        zh
    }
}

/// Firmware string of the controller the background thread opened.
///
/// The GUI never opens the device itself, so both the rail and the About card
/// read it from the shared slot; an empty slot means the thread has not
/// connected yet and is drawn as a dash.
fn firmware_label() -> String {
    let s = crate::cli::firmware();
    if s.is_empty() {
        "—".to_string()
    } else {
        s
    }
}

#[derive(Clone, Copy)]
struct Palette {
    name: &'static str,
    rail: Color32,
    bg: Color32,
    card: Color32,
    raised: Color32,
    accent: Color32,
}

const PALETTES: [Palette; 4] = [
    // Water Lilies: cool blues and lilac, the calm pond at dusk.
    Palette {
        name: "睡莲",
        rail: Color32::from_rgb(0x07, 0x09, 0x0e),
        bg: Color32::from_rgb(0x0a, 0x0d, 0x13),
        card: Color32::from_rgb(0x10, 0x14, 0x1c),
        raised: Color32::from_rgb(0x19, 0x1e, 0x28),
        accent: Color32::from_rgb(0x9d, 0xb8, 0xd8),
    },
    // Impression Sunrise: warm orange over cool grey water.
    Palette {
        name: "日出",
        rail: Color32::from_rgb(0x0c, 0x0a, 0x0a),
        bg: Color32::from_rgb(0x12, 0x0f, 0x0e),
        card: Color32::from_rgb(0x1a, 0x16, 0x14),
        raised: Color32::from_rgb(0x24, 0x1e, 0x1b),
        accent: Color32::from_rgb(0xe8, 0x8b, 0x52),
    },
    // Wheat Field: gold and olive.
    Palette {
        name: "麦田",
        rail: Color32::from_rgb(0x0a, 0x0b, 0x08),
        bg: Color32::from_rgb(0x0f, 0x11, 0x0c),
        card: Color32::from_rgb(0x16, 0x19, 0x12),
        raised: Color32::from_rgb(0x1f, 0x23, 0x19),
        accent: Color32::from_rgb(0xd6, 0xbb, 0x63),
    },
    // Morning mist over the Seine: sage and pale green.
    Palette {
        name: "晨雾",
        rail: Color32::from_rgb(0x08, 0x0b, 0x0a),
        bg: Color32::from_rgb(0x0c, 0x10, 0x0f),
        card: Color32::from_rgb(0x12, 0x17, 0x16),
        raised: Color32::from_rgb(0x1b, 0x21, 0x1f),
        accent: Color32::from_rgb(0x86, 0xb8, 0xa4),
    },
];

fn theme() -> Palette {
    let idx = THEME.load(std::sync::atomic::Ordering::Relaxed);
    PALETTES[idx.min(PALETTES.len() - 1)]
}

fn bg() -> Color32 {
    theme().bg
}
fn card() -> Color32 {
    theme().card
}
fn raised() -> Color32 {
    theme().raised
}
fn rail_bg() -> Color32 {
    theme().rail
}
fn accent() -> Color32 {
    theme().accent
}

static THEME: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

const TEXT: Color32 = Color32::from_rgb(0xee, 0xf0, 0xf5);
const TEXT2: Color32 = Color32::from_rgb(0xa3, 0xa9, 0xb8);
const MUTED: Color32 = Color32::from_rgb(0x7a, 0x82, 0x96);

const RAIL_W: f32 = 240.0;
const PAD: f32 = 24.0;
const FPS: u64 = 60;

fn hairline() -> Color32 {
    Color32::from_rgba_unmultiplied(238, 240, 245, 22)
}

/// Firmware effect names in the vendor UI's words.
fn fw_label(id: &str) -> (&'static str, &'static str) {
    match id {
        "off" => ("熄灭", "Off"),
        "static" => ("常亮", "Solid"),
        "breathing" => ("呼吸", "Breathing"),
        "spectrum-cycle" => ("色轮", "Spectrum cycle"),
        "rainbow" => ("彩虹", "Rainbow"),
        "rainbow-breathing" => ("彩息", "Rainbow breathing"),
        "wave" => ("波浪", "Wave"),
        "random-flicker" => ("随机闪", "Random flicker"),
        _ => ("效果", "Effect"),
    }
}

fn anim_uses_color(id: &str) -> bool {
    matches!(
        id,
        "static"
            | "breathing"
            | "pulse"
            | "heartbeat"
            | "breathe-gradient"
            | "candle"
            | "chase"
            | "bounce"
            | "radar"
            | "meter"
            | "wave"
            | "orbit"
            | "breathe-dual"
            | "stack"
            | "zipper"
            | "sparkle"
    )
}

fn fw_uses_color(id: &str) -> bool {
    matches!(
        id,
        "static" | "breathing" | "flashing" | "red-pulse" | "wave-propagation"
    )
}

const SWATCHES: [[u8; 3]; 8] = [
    [255, 255, 255],
    [0x4c, 0xc3, 0x8a],
    [0x5e, 0xa8, 0xff],
    [0x9b, 0x8c, 0xff],
    [0xff, 0x6b, 0x6b],
    [0xf0, 0xb4, 0x62],
    [0x2b, 0x30, 0x3c],
    [0x00, 0x00, 0x00],
];

enum Link {
    /// The GUI owns the controller and streams frames itself.
    Direct { ctl: AuraController, direct_ch: u8 },
    /// Something else holds the device; the GUI only updates the shared config.
    ConfigOnly(String),
}

#[derive(PartialEq, Clone, Copy)]
enum Chan {
    Rgb,
    Hsv,
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Main,
    Settings,
}

#[derive(PartialEq, Clone, Copy)]
enum Pick {
    Anim(usize),
    Fw(usize),
    Music(usize),
}

struct App {
    pick: Pick,
    chan: Chan,
    color: Rgb,
    color2: Rgb,
    editing_alt: bool,
    hue: f32,
    sat: f32,
    val: f32,
    hex_buf: String,
    leds: usize,
    /// LED count per zone. `leds` is only ever the count of the selected zone,
    /// because that is what the preview and the frame builder need.
    zone_leds: [usize; config::ZONES],
    zone_idx: usize,
    start: Instant,
    last_send: Instant,
    fw_sent: Option<usize>,
    scrolled: bool,
    /// Global modifiers applied on top of every animation.
    sat_scale: f32,
    bright: f32,
    speed: f32,
    fps: u64,
    page: Page,
    autostart: bool,
    autostart_failed: bool,
    tray: Option<Tray>,
    close_prompt: bool,
    allow_close: bool,
    /// "tray" / "close" when the user asked not to be prompted again.
    remembered_close: Option<String>,
    remember_close: bool,
    board: String,
    theme_idx: usize,
    /// Per-LED overrides laid over the animation: `Some` pins that LED to its
    /// own colour, `None` lets the animation drive it. Pinning one LED never
    /// stops the rest from animating.
    perled: Vec<Option<Rgb>>,
    /// Which LED the picker edits, if any.
    sel_led: Option<usize>,
    /// The frame drawn last, so the picker can start from the colour an
    /// unpinned LED is showing right now instead of jumping to black.
    last_frame: Vec<Rgb>,
    /// When a colour last changed; the defaults file is written once the user
    /// stops moving the picker instead of on every drag frame.
    color_dirty: Option<Instant>,
    /// Render endpoint to capture for music mode; None follows the system.
    audio_device: Option<String>,
    /// One-shot: hide the window after the first frame when started by autostart.
    start_hidden: bool,
    /// Pre-logon boot task registered (runs as SYSTEM before anyone logs in).
    boot_start: bool,
    boot_failed: bool,
    /// Spectrum panel: 0 = bars, 1 = curve.
    spec_mode: u8,
    /// Layer a kick pulse on top of the loudness.
    kick: bool,
    /// Loudness smoothing: 0 = snappy, 1 = calm.
    level_smooth: f32,
    /// Hit smoothing: 0 = sharp short hits, 1 = long soft swells.
    kick_smooth: f32,
    /// Saved custom colours.
    presets: Vec<Rgb>,
    /// Hidden to the tray by us (not by the window manager).
    tray_hidden: bool,
    /// True while the background thread is driving the strip instead of us.
    stream_hidden: bool,
    /// When to retry taking the controller back after being shown again.
    reopen_at: Instant,
    /// Frame interval measured for the music envelope.
    smooth_at: Instant,
    /// Which aurora palette is active.
    aurora_scheme: u8,
    /// Gate against the recent average of the onset function.
    sens_ratio: f32,
    /// Fixed part of the gate; raises the bar for quiet material.
    sens_floor: f32,
    /// Which onset function runs: 0 SuperFlux, 1 energy, 2 low band.
    detector: u8,
    /// Which frequency band each LED listens to. Empty or short means the even
    /// low-to-high spread.
    band_map: Vec<usize>,
    /// Rolling history for the follow-animation plot: timestamp, raw level,
    /// smoothed level, hit pulse.
    env: std::collections::VecDeque<[f32; 4]>,
    /// When the next envelope sample is due. A deadline, not an accumulator:
    /// `dt` is clamped to 1 ms for the smoother, so any repaint rate above
    /// 1 kHz would still inflate an accumulator and speed the trace up.
    env_next: Instant,
    /// Attack/release smoothing for the music modes.
    smooth: crate::music::Smoother,
    /// Folded rail groups: bit0 effects, bit1 music.
    rail_fold: u8,
    /// False when a boot-time daemon already owns the LED stream.
    stream_owned: bool,
    stream_recheck: Instant,
    link: Link,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);

        // The palette has to be resolved before the style is installed, or the
        // first frame paints with the default theme.
        let d = config::load();
        LANG.store(d.lang.unwrap_or(0).min(1), std::sync::atomic::Ordering::Relaxed);
        spawn_show_listener(cc.egui_ctx.clone());
        let theme_idx = d.theme.unwrap_or(0).min(PALETTES.len() - 1);
        THEME.store(theme_idx, std::sync::atomic::Ordering::Relaxed);
        install_style(&cc.egui_ctx);
        let mut initial = Pick::Anim(7);
        if let Some(name) = d.anim.as_deref() {
            if let Some(rest) = name.strip_prefix("music:") {
                if let Some(i) = crate::music::index_of(rest) {
                    initial = Pick::Music(i);
                }
            } else if let Some(rest) = name.strip_prefix("fw:") {
                if let Some(i) = Effect::all().iter().position(|(n, _)| *n == rest) {
                    initial = Pick::Fw(i);
                }
            } else if let Some(i) = Animation::names().iter().position(|(n, _, _)| *n == name) {
                initial = Pick::Anim(i);
            }
        }
        let color = d.color_rgb().unwrap_or(Rgb::new(255, 176, 98));
        let (h, s, v) = color.to_hsv();
        let color2 = d.color2_rgb().unwrap_or_else(|| {
            let (h2, s2, v2) = color.to_hsv();
            Rgb::from_hsv(h2 + 180.0, s2.max(0.55), v2.max(0.55))
        });

        // The background thread owns the controller for the life of the process.
        // Opening it here as well re-inits the channel (init + capability read +
        // direct-mode handshake), which visibly resets the strip — that was the
        // flash every time the window came back.
        let link = Link::ConfigOnly(String::new());

        let leds = d.leds.unwrap_or(8).max(1);
        // Per-zone counts. A zone the user never set falls back to the older
        // single value, so a config written by an earlier build keeps working
        // and every zone starts out agreeing with it.
        let zone_idx0 = d.zone.unwrap_or(2).min(config::ZONES - 1);
        let mut zone_leds = [leds; config::ZONES];
        for (i, v) in d.zone_leds().iter().enumerate() {
            if let Some(n) = v {
                zone_leds[i] = (*n).max(1);
            }
        }
        let leds = zone_leds[zone_idx0];

        // Per-LED frequency binding. A short or absent list is filled with the
        // even spread, so the editor always has one handle per LED and a stale
        // map can never leave an LED dark.
        let mut band_map: Vec<usize> = d
            .band_map
            .as_deref()
            .map(|s| {
                s.split(',')
                    .filter_map(|t| t.trim().parse::<usize>().ok())
                    .take(crate::audio::BANDS)
                    .collect()
            })
            .unwrap_or_default();
        if band_map.len() < leds {
            let from = band_map.len();
            for i in from..leds {
                band_map.push(crate::music::default_band(i, leds));
            }
        }
        band_map.truncate(leds);
        // Overrides from the file. A `-` slot means "let the animation drive
        // this one"; a stale count is tolerated, the rest just stays unpinned.
        let mut perled: Vec<Option<Rgb>> = vec![None; leds];
        if let Some(list) = d.perled.as_deref() {
            for (i, part) in list.split(',').take(leds).enumerate() {
                let part = part.trim();
                if part.is_empty() || part == "-" {
                    continue;
                }
                if let Some(c) = Rgb::parse(part) {
                    perled[i] = Some(c);
                }
            }
        }

        // spectrum packs the panel mode and the circled band range.
        let spec = d.spectrum.clone().unwrap_or_default();
        let mut sp = spec.split(',');
        let spec_mode = sp.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0u8);
        let kick = sp.next().map(|v| v.trim() == "1").unwrap_or(false);
        let level_smooth = sp
            .next()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .map(|v| (v.min(100) as f32) / 100.0)
            .unwrap_or(0.35);
        let kick_smooth = sp
            .next()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .map(|v| (v.min(100) as f32) / 100.0)
            .unwrap_or(0.35);
        let sens_ratio = sp
            .next()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .map(|v| (v.min(100) as f32) / 100.0)
            .unwrap_or(0.5);
        let sens_floor = sp
            .next()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .map(|v| (v.min(100) as f32) / 100.0)
            .unwrap_or(0.5);
        // Seventh field: which onset function to run. Configs written before
        // the choice existed stop at six and get SuperFlux.
        let detector = sp
            .next()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(0)
            .min(2) as u8;
        crate::audio::set_detector(detector);

        let audio_device = d.audio_device.clone().filter(|s| !s.is_empty());
        crate::audio::set_target(audio_device.clone());

        App {
            pick: initial,
            chan: Chan::Rgb,
            color,
            color2,
            editing_alt: false,
            hue: h,
            sat: s,
            val: v,
            hex_buf: format!("{:02X}{:02X}{:02X}", color.r, color.g, color.b),
            leds,
            zone_leds,
            zone_idx: zone_idx0,
            start: Instant::now(),
            last_send: Instant::now() - Duration::from_secs(1),
            fw_sent: None,
            scrolled: false,
            sat_scale: d.saturation.unwrap_or(1.0),
            bright: d.brightness.unwrap_or(1.0),
            speed: d.speed.unwrap_or(1.0),
            fps: d.fps.unwrap_or(60).clamp(30, 240),
            page: if std::env::var_os("AURA_OPEN_SETTINGS").is_some() {
                Page::Settings
            } else {
                Page::Main
            },
            autostart: crate::ffi::autostart_enabled(),
            autostart_failed: false,
            tray: build_tray(&cc.egui_ctx),
            close_prompt: false,
            allow_close: false,
            remembered_close: d.close_action.clone(),
            remember_close: false,
            theme_idx,
            board: crate::ffi::registry_string(
                "HARDWARE\\DESCRIPTION\\System\\BIOS",
                "BaseBoardProduct",
            )
            .unwrap_or_default(),
            perled,
            audio_device,
            start_hidden: START_HIDDEN.load(std::sync::atomic::Ordering::Relaxed),
            spec_mode,
            kick,
            level_smooth,
            kick_smooth,
            sens_ratio,
            sens_floor,
            detector,
            band_map,
            env: std::collections::VecDeque::with_capacity(ENV_LEN + 1),
            env_next: Instant::now(),
            tray_hidden: false,
            stream_hidden: false,
            reopen_at: Instant::now(),
            smooth_at: Instant::now(),
            presets: d
                .presets
                .clone()
                .unwrap_or_default()
                .split(',')
                .filter_map(|t| Rgb::parse(t.trim()))
                .take(MAX_PRESETS)
                .collect(),
            aurora_scheme: d.aurora.unwrap_or(0) as u8 % AURORA.len() as u8,
            smooth: crate::music::Smoother::default(),
            rail_fold: d.rail_fold.unwrap_or(0),
            boot_start: crate::ffi::boot_start_present(),
            boot_failed: false,
            stream_owned: !crate::ffi::stream_owner_present(),
            stream_recheck: Instant::now(),
            sel_led: None,
            last_frame: Vec::new(),
            color_dirty: None,
            link,
        }
    }

    fn anim(&self) -> Animation {
        match self.pick {
            Pick::Anim(i) => {
                let id = Animation::names()[i].0;
                if id == "aurora" {
                    let (_, _, c1, c2) = AURORA[(self.aurora_scheme as usize) % AURORA.len()];
                    return Animation::Aurora {
                        c1: Rgb::new(c1[0], c1[1], c1[2]),
                        c2: Rgb::new(c2[0], c2[1], c2[2]),
                    };
                }
                Animation::parse2(id, self.color, self.color2).unwrap_or(Animation::Off)
            }
            // Firmware effects run on the controller; the preview shows a close
            // local match so the strip and the window do not disagree wildly.
            Pick::Fw(i) => match Effect::all()[i].0 {
                "off" => Animation::Off,
                "static" => Animation::Static(self.color),
                "breathing" | "rainbow-breathing" => Animation::Breathing {
                    color: self.color,
                    period: 3.0,
                },
                "flashing" | "red-pulse" => Animation::Heartbeat { color: self.color },
                "rainbow" => Animation::Rainbow {
                    cycles_per_sec: 0.1,
                    spread: 360.0,
                },
                "spectrum-cycle" | "spectrum-cycle-chase" => Animation::SpectrumCycle {
                    cycles_per_sec: 0.1,
                },
                "wave" | "wave-propagation" => Animation::Wave {
                    c1: self.color,
                    c2: self.color2,
                },
                _ => Animation::Static(self.color),
            },
            // Music frames are built from the analyser, never from an Animation.
            Pick::Music(_) => Animation::Off,
        }
    }

    fn uses_color(&self) -> bool {
        match self.pick {
            Pick::Anim(i) => anim_uses_color(Animation::names()[i].0),
            Pick::Music(_) => true,
            Pick::Fw(i) => fw_uses_color(Effect::all()[i].0),
        }
    }

    fn mods(&self) -> fx::Mods {
        fx::Mods {
            saturation: self.sat_scale,
            brightness: self.bright,
            speed: self.speed,
        }
    }

    /// Keep every per-LED vector the same length as the strip.
    ///
    /// Growing keeps the existing bindings and fills the new LEDs with the even
    /// spread; shrinking drops the tail. Both the colour overrides and the
    /// frequency map have to move together or the editor shows handles for LEDs
    /// that do not exist.
    fn sync_led_slots(&mut self) {
        self.perled.resize(self.leds, None);
        if self.band_map.len() < self.leds {
            let from = self.band_map.len();
            for i in from..self.leds {
                self.band_map.push(crate::music::default_band(i, self.leds));
            }
        }
        self.band_map.truncate(self.leds);
    }

    fn frame_colors(&self) -> Vec<Rgb> {
        // Music modes are driven by what the machine is playing, not by the
        // clock, so they never touch the animation engine.
        if let Pick::Music(i) = self.pick {
            let snap = crate::audio::current();
            let frame = crate::music::render(
                i,
                self.start.elapsed().as_secs_f32(),
                &self.smooth,
                snap.live,
                &self.band_map,
                snap.beat,
                [self.color, self.color2],
                self.leds,
                self.react(),
            );
            return self.overlay_leds(frame);
        }
        let frame = self
            .anim()
            .render(self.start.elapsed().as_secs_f32(), self.leds, self.mods());
        // An LED with its own colour keeps animating: the animation decides how
        // bright that LED is at this instant, the LED's colour decides what
        // light it is. Multiplying by the frame's peak channel leaves the motion
        // (chase, breathing, wave) untouched and only swaps the hue.
        self.overlay_leds(frame)
    }

    /// How the music effects react; loudness is the base, kick is a layer.
    fn react(&self) -> crate::music::React {
        crate::music::React {
            kick: self.kick,
            level_smooth: self.level_smooth,
            kick_smooth: self.kick_smooth,
        }
    }

    /// Apply the per-LED colour overrides on top of a rendered frame.
    fn overlay_leds(&self, frame: Vec<Rgb>) -> Vec<Rgb> {
        frame
            .iter()
            .enumerate()
            .map(|(i, a)| match self.perled.get(i).copied().flatten() {
                Some(p) => {
                    let v = a.r.max(a.g).max(a.b) as f32 / 255.0;
                    p.scale(v)
                }
                None => *a,
            })
            .collect()
    }

    fn persist(&self) {
        let d = config::Defaults {
            zone: Some(self.zone_idx),
            leds: Some(self.leds),
            anim: Some(match self.pick {
                Pick::Anim(i) => Animation::names()[i].0.to_string(),
                Pick::Fw(i) => format!("fw:{}", Effect::all()[i].0),
                Pick::Music(i) => format!("music:{}", crate::music::id(i)),
            }),
            color: Some(format!(
                "{:02x}{:02x}{:02x}",
                self.color.r, self.color.g, self.color.b
            )),
            color2: Some(format!(
                "{:02x}{:02x}{:02x}",
                self.color2.r, self.color2.g, self.color2.b
            )),
            saturation: Some(self.sat_scale),
            brightness: Some(self.bright),
            speed: Some(self.speed),
            fps: Some(self.fps),
            theme: Some(self.theme_idx),
            lang: Some(lang()),
            close_action: self.remembered_close.clone(),
            audio_device: self.audio_device.clone(),
            spectrum: Some(format!(
                "{},{},{},{},{},{},{}",
                self.spec_mode,
                u8::from(self.kick),
                (self.level_smooth * 100.0).round() as u32,
                (self.kick_smooth * 100.0).round() as u32,
                (self.sens_ratio * 100.0).round() as u32,
                (self.sens_floor * 100.0).round() as u32,
                self.detector
            )),
            rail_fold: Some(self.rail_fold),
            aurora: Some(self.aurora_scheme),
            zone_leds: Some(
                self.zone_leds
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
            ),
            band_map: Some(
                self.band_map
                    .iter()
                    .map(|b| b.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
            ),
            presets: Some(
                self.presets
                    .iter()
                    .map(|c| format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b))
                    .collect::<Vec<_>>()
                    .join(","),
            ),
            perled: Some(
                self.perled
                    .iter()
                    .take(self.leds)
                    .map(|slot| match slot {
                        Some(c) => format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b),
                        None => "-".to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(","),
            ),
        };
        let _ = config::save(&d);
    }

    /// Effects that take two colours.
    fn two_color(&self) -> bool {
        matches!(self.pick, Pick::Anim(i) if matches!(
            Animation::names()[i].0,
            "dual"
                | "collide"
                | "wave"
                | "comet"
                | "breathe-gradient"
                | "orbit"
                | "breathe-dual"
                | "stack"
                | "zipper"
        ))
    }

    /// Aurora ignores the picker and uses one of its own palettes.
    fn is_aurora(&self) -> bool {
        matches!(self.pick, Pick::Anim(i) if Animation::names()[i].0 == "aurora")
    }

    fn select_alt(&mut self, alt: bool) {
        if self.editing_alt == alt {
            return;
        }
        self.editing_alt = alt;
        let c = self.active_color();
        self.set_color(c);
    }

    /// The colour the picker is editing: the selected LED's own colour, or the
    /// picker's own snapshot while that LED still follows the animation, or the
    /// animation's primary/secondary colour.
    ///
    /// Never reads the live frame: `last_frame` changes 60 times a second, and
    /// feeding that back into the sliders made them drift on their own.
    fn active_color(&self) -> Rgb {
        if let Some(i) = self.sel_led {
            if let Some(Some(c)) = self.perled.get(i) {
                return *c;
            }
            return Rgb::from_hsv(self.hue, self.sat, self.val);
        }
        if self.editing_alt {
            self.color2
        } else {
            self.color
        }
    }

    /// What an LED is showing right now — only used to seed the picker once,
    /// when that LED is selected.
    fn colour_of_led(&self, i: usize) -> Rgb {
        match self.perled.get(i).copied().flatten() {
            Some(c) => c,
            None => self.last_frame.get(i).copied().unwrap_or(self.color),
        }
    }

    fn store_color(&mut self, c: Rgb) {
        if let Some(i) = self.sel_led {
            if i < self.perled.len() {
                // Editing the selected LED pins it; every other LED keeps
                // following the animation.
                self.perled[i] = Some(c);
                self.color_dirty = Some(Instant::now());
                return;
            }
        }
        if self.editing_alt {
            self.color2 = c;
        } else {
            self.color = c;
        }
        self.color_dirty = Some(Instant::now());
    }

    /// Push a colour into the picker's hue/sat/val and the hex field, without
    /// changing what that colour belongs to.
    fn sync_picker(&mut self, c: Rgb) {
        let (h, s, v) = c.to_hsv();
        self.hue = h;
        self.sat = s;
        self.val = v;
        self.hex_buf = format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b);
    }

    fn set_color(&mut self, c: Rgb) {
        self.store_color(c);
        self.sync_picker(c);
    }

    /// Put the selected LED back under the animation's control.
    fn release_led(&mut self) {
        if let Some(i) = self.sel_led {
            if i < self.perled.len() {
                self.perled[i] = None;
                self.color_dirty = Some(Instant::now());
                let c = self.colour_of_led(i);
                self.sync_picker(c);
            }
        }
    }

    /// Release every LED at once.
    fn release_all_leds(&mut self) {
        if self.perled.iter().all(Option::is_none) {
            return;
        }
        for slot in self.perled.iter_mut() {
            *slot = None;
        }
        self.color_dirty = Some(Instant::now());
        self.sync_picker(self.active_color());
    }

    fn select_led(&mut self, i: usize) {
        // Clicking the selected LED again drops the selection, so a stray click
        // cannot leave the picker pointed at an LED the user forgot about.
        if self.sel_led == Some(i) {
            self.sel_led = None;
            let c = self.active_color();
            self.sync_picker(c);
            return;
        }
        // Snapshot the LED's colour once. From here the picker owns the value;
        // it must not keep re-reading the animation.
        let seed = self.colour_of_led(i);
        self.sel_led = Some(i);
        self.sync_picker(seed);
    }

    fn report_line(&self) -> String {
        let (ch, n) = match &self.link {
            Link::Direct { direct_ch, .. } => (*direct_ch, self.leds),
            Link::ConfigOnly(_) => (self.zone_idx as u8, self.leds),
        };
        let frame = self.frame_colors();
        let first = frame.first().copied().unwrap_or(Rgb::new(0, 0, 0));
        format!(
            "EC 40 {:02X} 00 {:02X} {:02X} {:02X} {:02X}",
            ch | 0x80,
            n.min(255),
            first.r,
            first.g,
            first.b
        )
    }
}

fn open_controller(zone_idx: usize) -> Result<(AuraController, usize, u8), String> {
    let dev = crate::hid::enumerate()
        .into_iter()
        .find(|d| d.vendor_id == 0x0B05 && d.output_report_len == 65)
        .ok_or_else(|| "未找到 Aura 控制器".to_string())?;
    let ctl = AuraController::open(dev)?;
    let zone = ctl
        .zones
        .get(zone_idx)
        .ok_or_else(|| format!("分区 {zone_idx} 不存在"))?;
    let direct_ch = zone.direct_channel;
    Ok((ctl, zone_idx, direct_ch))
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let load = |fonts: &mut egui::FontDefinitions, key: &str, path: &str| {
        match std::fs::read(path) {
            Ok(bytes) => {
                fonts
                    .font_data
                    .insert(key.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
                true
            }
            Err(_) => false,
        }
    };

    let has_ui = load(&mut fonts, "ui", r"C:\Windows\Fonts\segoeui.ttf");
    let has_mono = load(&mut fonts, "mono", r"C:\Windows\Fonts\consola.ttf");
    let has_cjk = load(&mut fonts, "cjk", r"C:\Windows\Fonts\Deng.ttf");

    if has_ui {
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "ui".into());
    }
    if has_mono {
        fonts
            .families
            .get_mut(&FontFamily::Monospace)
            .unwrap()
            .insert(0, "mono".into());
    }
    if has_cjk {
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .push("cjk".into());
        fonts
            .families
            .get_mut(&FontFamily::Monospace)
            .unwrap()
            .push("cjk".into());
    }
    ctx.set_fonts(fonts);
}

fn install_style(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = bg();
        style.visuals.window_fill = card();
        style.visuals.extreme_bg_color = rail_bg();
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, hairline());
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, hairline());
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, hairline());
        style.visuals.selection.bg_fill = raised();
        style.visuals.selection.stroke = Stroke::new(1.0, accent());
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.text_styles = [
            (TextStyle::Small, FontId::proportional(12.0)),
            (TextStyle::Body, FontId::proportional(14.0)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Heading, FontId::proportional(17.0)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
        ]
        .into();
    });
}

// --- custom widgets ---------------------------------------------------------

fn sv_canvas(ui: &mut egui::Ui, hue: f32, sat: &mut f32, val: &mut f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(168.0), Sense::click_and_drag());

    let hc = Rgb::from_hsv(hue, 1.0, 1.0);
    let pure = Color32::from_rgb(hc.r, hc.g, hc.b);

    let mut mesh = egui::Mesh::default();
    let i0 = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), Color32::WHITE);
    let i1 = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.right_top(), pure);
    let i2 = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.right_bottom(), Color32::BLACK);
    let i3 = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_bottom(), Color32::BLACK);
    mesh.add_triangle(i0, i1, i2);
    mesh.add_triangle(i0, i2, i3);
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, hairline()),
        egui::StrokeKind::Inside,
    );

    let mut changed = false;
    if (resp.clicked() || resp.dragged()) && resp.interact_pointer_pos().is_some() {
        let p = resp.interact_pointer_pos().unwrap();
        *sat = ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        *val = 1.0 - ((p.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        changed = true;
    }

    let p = egui::pos2(
        rect.left() + *sat * rect.width(),
        rect.top() + (1.0 - *val) * rect.height(),
    );
    ui.painter().circle_stroke(p, 6.0, Stroke::new(1.5, Color32::WHITE));
    ui.painter()
        .circle_stroke(p, 7.5, Stroke::new(1.0, Color32::from_black_alpha(140)));
    changed
}

fn hue_rail(ui: &mut egui::Ui, hue: &mut f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(22.0, 168.0), Sense::click_and_drag());

    const SEGS: usize = 24;
    let mut mesh = egui::Mesh::default();
    for i in 0..=SEGS {
        let t = i as f32 / SEGS as f32;
        let c = Rgb::from_hsv(t * 360.0, 1.0, 1.0);
        let col = Color32::from_rgb(c.r, c.g, c.b);
        let y = rect.top() + t * rect.height();
        mesh.colored_vertex(egui::pos2(rect.left(), y), col);
        mesh.colored_vertex(egui::pos2(rect.right(), y), col);
        if i < SEGS {
            let a = (i * 2) as u32;
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 1, a + 2, a + 3);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    ui.painter().rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, hairline()),
        egui::StrokeKind::Inside,
    );

    let mut changed = false;
    if (resp.clicked() || resp.dragged()) && resp.interact_pointer_pos().is_some() {
        let p = resp.interact_pointer_pos().unwrap();
        *hue = (((p.y - rect.top()) / rect.height()).clamp(0.0, 1.0) * 360.0).min(359.9);
        changed = true;
    }

    let y = rect.top() + (*hue / 360.0) * rect.height();
    let bar = Rect::from_min_max(
        egui::pos2(rect.left() - 3.0, y - 1.5),
        egui::pos2(rect.right() + 3.0, y + 1.5),
    );
    ui.painter().rect_filled(bar, CornerRadius::same(2), Color32::WHITE);
    changed
}

/// The LEDs plus their index ticks — the signature detail.
///
/// With `editable` the strip becomes hit-testable: a click on (or near) a bulb
/// reports that bulb's index, which is how per-LED editing picks its target.
/// `pinned` marks the bulbs that hold their own colour; their index tick turns
/// accent so the override is visible without changing the bulb itself.
fn led_strip(
    ui: &mut egui::Ui,
    frame: &[Rgb],
    selected: Option<usize>,
    pinned: &[bool],
    editable: bool,
) -> Option<usize> {
    let n = frame.len().clamp(1, 24);
    let d = 36.0;
    let gap = 18.0;
    let total = n as f32 * d + (n - 1) as f32 * gap;
    let sense = if editable { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 72.0), sense);
    let x0 = rect.left() + ((rect.width() - total) / 2.0).max(0.0);
    let cy = rect.top() + d / 2.0 + 4.0;

    for (i, c) in frame.iter().take(n).enumerate() {
        let x = x0 + i as f32 * (d + gap) + d / 2.0;
        let center = egui::pos2(x, cy);
        let col = Color32::from_rgb(c.r, c.g, c.b);
        ui.painter().circle_filled(center, d / 2.0, col);
        let ring = if selected == Some(i) {
            Stroke::new(2.0, accent())
        } else if pinned.get(i).copied().unwrap_or(false) {
            Stroke::new(1.0, accent().gamma_multiply(0.55))
        } else if editable && resp.hovered() && ui.rect_contains_pointer(rect) {
            Stroke::new(1.0, Color32::from_white_alpha(70))
        } else {
            Stroke::new(1.0, Color32::from_white_alpha(30))
        };
        ui.painter().circle_stroke(center, d / 2.0, ring);
        let tick = if selected == Some(i) {
            accent()
        } else if pinned.get(i).copied().unwrap_or(false) {
            accent().gamma_multiply(0.75)
        } else {
            MUTED
        };
        ui.painter().text(
            egui::pos2(x, cy + d / 2.0 + 14.0),
            egui::Align2::CENTER_CENTER,
            format!("{i}"),
            FontId::monospace(10.0),
            tick,
        );
    }

    if editable && resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            for i in 0..n {
                let x = x0 + i as f32 * (d + gap) + d / 2.0;
                if (p - egui::pos2(x, cy)).length() <= d / 2.0 + 6.0 {
                    return Some(i);
                }
            }
        }
    }
    None
}

/// 40 -> "40", 1600 -> "1.6k", 12000 -> "12k"
fn hz_label(i: usize) -> String {
    let hz = crate::audio::band_hz(i.min(crate::audio::BANDS - 1));
    if hz >= 1000.0 {
        let k = hz / 1000.0;
        if k >= 10.0 {
            format!("{k:.0}k")
        } else {
            format!("{k:.1}k")
        }
    } else {
        format!("{hz:.0}")
    }
}

/// Frequency display under the preview: bars or a curve on a log axis.
fn spectrum_panel(
    ui: &mut egui::Ui,
    snap: &crate::audio::Snapshot,
    // How many bars to draw: the LED count, so the chart shows the same
    // resolution the strip can actually display instead of 512 bins nobody
    // can see.
    bars: usize,
    // The two picks, so the chart is drawn in the same colours as the strip.
    colors: [Rgb; 2],
    mode: &mut u8,
) {
    let n = crate::audio::BANDS;
    // One bar per LED: the analyser can separate 512 bands, but the strip can
    // only show as many steps as it has LEDs, and a 512-bar chart above an
    // eight-LED strip promises resolution that does not exist.
    let bars = bars.clamp(1, n);
    egui::Frame::NONE
        .fill(card())
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("频率", "Spectrum")).size(13.0).color(TEXT2));
                ui.add_space(12.0);
                if segmented(ui, tr("柱状", "Bars"), *mode == 0) {
                    *mode = 0;
                }
                ui.add_space(2.0);
                if segmented(ui, tr("曲线", "Curve"), *mode == 1) {
                    *mode = 1;
                }
                ui.add_space(14.0);
            });
            ui.add_space(12.0);
            let (rect, _resp) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 148.0), Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, CornerRadius::same(10), bg());
            let plot = Rect::from_min_max(
                egui::pos2(rect.left() + 12.0, rect.top() + 10.0),
                egui::pos2(rect.right() - 12.0, rect.bottom() - 22.0),
            );
            // Position along the plot, as a fraction of its width.
            let at = |frac: f32| plot.left() + plot.width() * frac;
            // Bars sit on cell centres. Anchoring them on the plot edges instead
            // would cut the first and last bar in half against the frame.
            let bar_x = |i: usize| at((i as f32 + 0.5) / bars as f32);
            // Loudest band inside bar i. A spectrum reads as peaks; averaging
            // flattens every peak into mush and hides the kick.
            let bar_value = |i: usize| {
                if !snap.live {
                    return 0.0;
                }
                let lo = i * n / bars;
                let hi = (((i + 1) * n) / bars).max(lo + 1).min(n);
                snap.bands[lo..hi].iter().cloned().fold(0.0f32, f32::max)
            };
            // The chart is the strip's own picture: same two colours, left to
            // right, so what the panel shows is what the LEDs will do.
            let [c1, c2] = colors;
            let mix = |t: f32| {
                let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
                Color32::from_rgb(f(c1.r, c2.r), f(c1.g, c2.g), f(c1.b, c2.b))
            };

            // Axis ticks, log spaced by construction of the bands. Positioned by
            // frequency, so they stay put whatever the bar count is.
            for hz in [40.0f32, 100.0, 250.0, 500.0, 1000.0, 2500.0, 5000.0, 10000.0] {
                let i = crate::audio::band_index_of(hz);
                let x = at(i as f32 / (n - 1).max(1) as f32);
                painter.line_segment(
                    [egui::pos2(x, plot.bottom()), egui::pos2(x, plot.bottom() + 4.0)],
                    Stroke::new(1.0, hairline()),
                );
                painter.text(
                    egui::pos2(x, rect.bottom() - 8.0),
                    egui::Align2::CENTER_CENTER,
                    hz_label(i),
                    FontId::monospace(9.0),
                    MUTED,
                );
            }

            if *mode == 0 {
                let bw = (plot.width() / bars as f32) * 0.62;
                for i in 0..bars {
                    let v = bar_value(i);
                    let x = bar_x(i);
                    let top = plot.bottom() - plot.height() * v.clamp(0.0, 1.0);
                    painter.rect_filled(
                        Rect::from_min_max(
                            egui::pos2(x - bw / 2.0, top),
                            egui::pos2(x + bw / 2.0, plot.bottom()),
                        ),
                        CornerRadius::same(2),
                        mix(i as f32 / (bars - 1).max(1) as f32),
                    );
                }
            } else {
                // A curve has no width to lose, so it keeps the analyser's full
                // 512-band resolution: the bars are limited by the strip, the
                // line is not.
                let pts: Vec<egui::Pos2> = (0..n)
                    .map(|i| {
                        let v = if snap.live { snap.bands[i] } else { 0.0 };
                        egui::pos2(
                            at(i as f32 / (n - 1).max(1) as f32),
                            plot.bottom() - plot.height() * v.clamp(0.0, 1.0),
                        )
                    })
                    .collect();
                for (i, w) in pts.windows(2).enumerate() {
                    painter.line_segment(
                        [w[0], w[1]],
                        Stroke::new(1.6, mix(i as f32 / (n - 1).max(1) as f32)),
                    );
                }
            }
        });
}

/// How many envelope samples are due at `now`, advancing `next` past them.
///
/// Split out of the frame loop so the property that matters can be tested
/// without a window: the sample rate must not depend on how often the caller
/// runs. egui repaints on every input event, so a per-call sample tied the
/// trace's scroll speed to the mouse.
pub fn env_due(next: &mut Instant, now: Instant, step: Duration) -> usize {
    if now.saturating_duration_since(*next) > step * 8 {
        // Woken from a stall (minimised, or the machine slept): resume from
        // now instead of dumping a burst of identical samples.
        *next = now;
    }
    let mut due = 0;
    // Bounded so a zero step cannot spin forever.
    while *next <= now && due < 8 {
        *next += step;
        due += 1;
    }
    due
}

/// Per-LED frequency binding: one draggable handle per LED on the log axis.
///
/// The default is an even low-to-high spread, which is what a spectrum strip
/// wants — but an eight-LED strip driven by 512 analyser bands means each LED
/// covers 64 of them, and somebody mixing music may want the bass on three
/// LEDs and everything above 2 kHz on one. Dragging is the direct expression of
/// "this LED listens there".
fn band_map_editor(ui: &mut egui::Ui, map: &mut [usize]) -> bool {
    let n = crate::audio::BANDS;
    let (rect, _resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 88.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(10), bg());
    let plot = Rect::from_min_max(
        egui::pos2(rect.left() + 18.0, rect.top() + 26.0),
        egui::pos2(rect.right() - 18.0, rect.bottom() - 26.0),
    );
    // Same log axis as the spectrum chart, so a handle sits under the bar it
    // is listening to.
    for hz in [40.0f32, 100.0, 250.0, 500.0, 1000.0, 2500.0, 5000.0, 10000.0] {
        let i = crate::audio::band_index_of(hz);
        let x = plot.left() + plot.width() * i as f32 / (n - 1) as f32;
        painter.line_segment(
            [
                egui::pos2(x, plot.top() - 4.0),
                egui::pos2(x, plot.bottom() + 4.0),
            ],
            Stroke::new(1.0, hairline()),
        );
        painter.text(
            egui::pos2(x, rect.bottom() - 8.0),
            egui::Align2::CENTER_CENTER,
            hz_label(i),
            FontId::monospace(9.0),
            MUTED,
        );
    }
    let cy = plot.center().y;
    painter.line_segment(
        [egui::pos2(plot.left(), cy), egui::pos2(plot.right(), cy)],
        Stroke::new(2.0, raised()),
    );

    let x_of = |b: usize| plot.left() + plot.width() * b.min(n - 1) as f32 / (n - 1) as f32;
    let mut changed = false;
    for i in 0..map.len() {
        let r = Rect::from_center_size(egui::pos2(x_of(map[i]), cy), Vec2::splat(18.0));
        let resp = ui.interact(r, ui.scope_id().with(("bandmap", i)), Sense::drag());
        if resp.dragged() {
            if let Some(p) = ui.ctx().pointer_interact_pos() {
                let t = ((p.x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0);
                let b = (t * (n - 1) as f32).round() as usize;
                if b != map[i] {
                    map[i] = b;
                    changed = true;
                }
            }
        }
        let x = x_of(map[i]);
        let active = resp.hovered() || resp.dragged();
        painter.circle_filled(
            egui::pos2(x, cy),
            7.0,
            if active {
                accent()
            } else {
                Color32::from_rgb(0x39, 0x39, 0x39)
            },
        );
        painter.text(
            egui::pos2(x, cy),
            egui::Align2::CENTER_CENTER,
            format!("{i}"),
            FontId::monospace(9.0),
            if active { Color32::BLACK } else { MUTED },
        );
        if active {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
    }
    changed
}

/// What the smoothing actually does to the signal.
///
/// Three traces: the raw analyser level (dim), the smoothed copy the lights
/// read (primary), and the hit pulse (secondary). The gap between the first two
/// *is* the "level" slider, and the decay of the third *is* the "hit" slider —
/// which is the only way to tune them by anything other than feel.
///
/// The x axis is wall clock time, not sample index. Index-based x tied the
/// scroll speed to how often samples were pushed, and egui repaints on every
/// input event — so moving the mouse scrolled the trace at mouse speed. With
/// time on the axis a sampling slip changes how dense the trace looks, never
/// how fast it moves. `window` is the number of seconds the plot spans.
fn envelope_plot(
    ui: &mut egui::Ui,
    env: &std::collections::VecDeque<[f32; 4]>,
    colors: [Rgb; 2],
    window: f32,
) {
    let (rect, _resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 104.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(10), bg());
    let plot = Rect::from_min_max(
        egui::pos2(rect.left() + 12.0, rect.top() + 8.0),
        egui::pos2(rect.right() - 12.0, rect.bottom() - 8.0),
    );
    // Quarter lines, so a trace can be read against a scale and not just
    // against its neighbour.
    for f in [0.25f32, 0.5, 0.75, 1.0] {
        let y = plot.bottom() - plot.height() * f;
        painter.line_segment(
            [egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)],
            Stroke::new(1.0, hairline()),
        );
    }
    let window = window.max(0.5);
    let t_now = env.back().map(|s| s[0]).unwrap_or(0.0);
    let t0 = t_now - window;
    let x_of = |t: f32| plot.left() + plot.width() * ((t - t0) / window).clamp(0.0, 1.0);
    let y_of = |v: f32| plot.bottom() - plot.height() * v.clamp(0.0, 1.0);
    let tinted = |c: Rgb, a: u8| Color32::from_rgba_unmultiplied(c.r, c.g, c.b, a);

    let mut raw = Vec::with_capacity(env.len());
    let mut smooth = Vec::with_capacity(env.len());
    let mut pulse = Vec::with_capacity(env.len());
    for s in env.iter() {
        let x = x_of(s[0]);
        raw.push(egui::pos2(x, y_of(s[1])));
        smooth.push(egui::pos2(x, y_of(s[2])));
        pulse.push(egui::pos2(x, y_of(s[3])));
    }
    for w in raw.windows(2) {
        painter.line_segment([w[0], w[1]], Stroke::new(1.0, Color32::from_white_alpha(55)));
    }
    for w in pulse.windows(2) {
        painter.line_segment([w[0], w[1]], Stroke::new(1.2, tinted(colors[1], 200)));
    }
    for w in smooth.windows(2) {
        painter.line_segment([w[0], w[1]], Stroke::new(1.8, tinted(colors[0], 255)));
    }
}

/// A titled box holding labelled 0..1 sliders, used above the spectrum chart.
///
/// Both boxes are given the same width and the same label column, so the two
/// slider groups line up instead of each sizing itself to its own text.
/// Shown in the status line while the background thread owns the strip.
const SHARED_STREAM: &str = "后台推帧";

const MAX_PRESETS: usize = 8;

/// Samples kept for the follow-animation plot: about four seconds at 60 fps.
const ENV_LEN: usize = 240;

/// Aurora palettes. This effect is picked for its look, so it ships its own
/// schemes instead of following the primary/secondary picker.
const AURORA: [(&str, &str, [u8; 3], [u8; 3]); 4] = [
    ("极夜", "Night", [0x1f, 0xbf, 0x75], [0x1e, 0x5f, 0xd6]),
    ("深海", "Deep", [0x1a, 0x8f, 0xa8], [0x7f, 0xd4, 0xff]),
    ("焰火", "Ember", [0xff, 0x7a, 0x2f], [0xb3, 0x1b, 0x4d]),
    ("霓虹", "Neon", [0xb0, 0x6b, 0xff], [0x23, 0xd3, 0xc0]),
];

const BLOCK_LABEL_W: f32 = 74.0;
const BLOCK_PAD: f32 = 14.0;

/// Duotone palettes for the music modes, all deliberately low-saturation.
///
/// Music lighting runs for hours, and a fully saturated pair of picks turns
/// into a headache long before the song ends. These are the pairs that still
/// read as two distinct colours on a strip that is often only eight LEDs long.
const MUSIC_PRESETS: [(&str, &str, [u8; 3], [u8; 3]); 6] = [
    ("雾蓝", "Mist", [0x7d, 0x93, 0xa8], [0xa8, 0xb8, 0xc4]),
    ("砂杏", "Sand", [0xb3, 0x9a, 0x86], [0xcb, 0xb8, 0xa6]),
    ("苔绿", "Moss", [0x8b, 0xa8, 0x8c], [0xb2, 0xc4, 0xb0]),
    ("藕荷", "Mauve", [0xa8, 0x94, 0xa8], [0xc4, 0xb6, 0xc6]),
    ("烟粉", "Blush", [0xc1, 0x9f, 0x9a], [0xd7, 0xc1, 0xbc]),
    ("墨青", "Slate", [0x6f, 0x88, 0x90], [0x9f, 0xb4, 0xbc]),
];

fn slider_block(ui: &mut egui::Ui, title: &str, rows: &mut [(&str, &mut f32)], width: f32) {
    egui::Frame::NONE
        .fill(bg())
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(BLOCK_PAD as i8))
        .show(ui, |ui| {
            // Frames inherit the parent layout; inside a horizontal row that
            // would put the title and every slider on one line.
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.label(RichText::new(title).size(12.0).color(TEXT2));
                ui.add_space(10.0);
                let slider_w = width - BLOCK_LABEL_W - 6.0;
                for (label, value) in rows.iter_mut() {
                    ui.horizontal(|ui| {
                        let (cell, _) =
                            ui.allocate_exact_size(Vec2::new(BLOCK_LABEL_W, 22.0), Sense::hover());
                        ui.painter().text(
                            egui::pos2(cell.left(), cell.center().y),
                            egui::Align2::LEFT_CENTER,
                            *label,
                            FontId::proportional(12.0),
                            MUTED,
                        );
                        ui.spacing_mut().slider_width = slider_w.max(80.0);
                        ui.add(egui::Slider::new(&mut **value, 0.0..=1.0).show_value(false));
                    });
                    ui.add_space(6.0);
                }
            });
        });
}

/// A collapsible group header. Returns true when clicked.
fn fold_header(ui: &mut egui::Ui, label: &str, folded: bool) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), raised());
    }
    let col = if resp.hovered() { TEXT } else { MUTED };
    // A drawn chevron: the ▾/▸ glyphs are missing from the loaded UI font.
    let c = egui::pos2(rect.left() + 12.0, rect.center().y);
    let d = 3.5;
    let pts = if folded {
        [c + Vec2::new(-d, -d), c + Vec2::new(d, 0.0), c + Vec2::new(-d, d)]
    } else {
        [c + Vec2::new(-d, -d), c + Vec2::new(0.0, d), c + Vec2::new(d, -d)]
    };
    ui.painter()
        .add(egui::Shape::line(pts.to_vec(), Stroke::new(1.4, col)));
    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
        col,
    );
    resp.clicked()
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(MUTED));
    ui.add_space(8.0);
}

/// One navigation row: 32 high, 8 radius, amber tick when selected.
fn row(ui: &mut egui::Ui, label: &str, selected: bool) -> (bool, Rect) {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());

    if selected || resp.hovered() {
        let fill = if selected {
            raised()
        } else {
            Color32::from_white_alpha(6)
        };
        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
    }
    if selected {
        let tick = Rect::from_min_size(
            egui::pos2(rect.left() + 6.0, rect.top() + 10.0),
            Vec2::new(2.0, 12.0),
        );
        ui.painter().rect_filled(tick, CornerRadius::same(1), accent());
    }
    ui.painter().text(
        egui::pos2(rect.left() + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        if selected { TEXT } else { TEXT2 },
    );
    ui.add_space(2.0);
    (resp.clicked(), rect)
}

/// Row of small buttons for choosing the zone.
fn zone_picker(ui: &mut egui::Ui, current: &mut usize, count: usize) -> bool {
    let mut changed = false;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        tr("分区", "Zone"),
        FontId::proportional(12.0),
        MUTED,
    );
    let shown = count.clamp(1, 6);
    let mut x = rect.right() - shown as f32 * 28.0 + 4.0;
    for z in 0..shown {
        let cell = Rect::from_min_size(egui::pos2(x, rect.center().y - 11.0), Vec2::new(24.0, 22.0));
        let resp = ui.interact(cell, ui.id().with(("zone", z)), Sense::click());
        let active = *current == z;
        let fill = if active {
            raised()
        } else if resp.hovered() {
            Color32::from_white_alpha(8)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(cell, CornerRadius::same(6), fill);
        if active {
            ui.painter().rect_stroke(
                cell,
                CornerRadius::same(6),
                Stroke::new(1.0, accent()),
                egui::StrokeKind::Inside,
            );
        }
        ui.painter().text(
            cell.center(),
            egui::Align2::CENTER_CENTER,
            format!("{z}"),
            FontId::monospace(11.0),
            if active { TEXT } else { MUTED },
        );
        if resp.clicked() && !active {
            *current = z;
            changed = true;
        }
        x += 28.0;
    }
    changed
}

/// Four palette dots; returns the newly chosen index.
fn theme_picker(ui: &mut egui::Ui, current: usize) -> Option<usize> {
    let mut picked = None;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        tr("主题", "Theme"),
        FontId::proportional(12.0),
        MUTED,
    );
    let mut x = rect.right() - PALETTES.len() as f32 * 26.0 + 8.0;
    for (i, p) in PALETTES.iter().enumerate() {
        let cell = Rect::from_center_size(
            egui::pos2(x + 8.0, rect.center().y),
            Vec2::splat(16.0),
        );
        let resp = ui.interact(cell, ui.id().with(("theme", i)), Sense::click());
        ui.painter().circle_filled(cell.center(), 8.0, p.accent);
        ui.painter().circle_stroke(
            cell.center(),
            8.0,
            Stroke::new(
                if i == current { 1.5 } else { 1.0 },
                if i == current {
                    TEXT
                } else if resp.hovered() {
                    Color32::from_white_alpha(90)
                } else {
                    Color32::from_white_alpha(28)
                },
            ),
        );
        if resp.clicked() && i != current {
            picked = Some(i);
        }
        x += 26.0;
    }
    picked
}

/// A gear drawn with strokes, so it stays crisp at 14 px.
fn gear_icon(ui: &egui::Ui, rect: Rect, color: Color32) {
    let c = rect.center();
    let r = rect.width() * 0.30;
    let p = ui.painter();
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        let (s, co) = a.sin_cos();
        let d = Vec2::new(co, s);
        let t = Vec2::new(-s, co) * (r * 0.28);
        let base = c + d * (r * 0.95);
        let tip = c + d * (r * 1.42);
        p.line_segment([base - t, tip - t], Stroke::new(1.6, color));
        p.line_segment([base + t, tip + t], Stroke::new(1.6, color));
    }
    p.circle_stroke(c, r, Stroke::new(1.6, color));
    p.circle_stroke(c, r * 0.38, Stroke::new(1.6, color));
}

/// Settings entry, right-aligned with its gear.
fn settings_row(ui: &mut egui::Ui, active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if active {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), raised());
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), Color32::from_white_alpha(6));
    }
    let color = if active || resp.hovered() { TEXT } else { TEXT2 };
    ui.painter().text(
        egui::pos2(rect.left() + 4.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        format!("v{}", env!("CARGO_PKG_VERSION")),
        FontId::monospace(10.0),
        Color32::from_white_alpha(70),
    );
    let gear = Rect::from_center_size(
        egui::pos2(rect.right() - 10.0, rect.center().y),
        Vec2::splat(15.0),
    );
    gear_icon(ui, gear, color);
    ui.painter().text(
        egui::pos2(gear.left() - 10.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        tr("设置", "Settings"),
        FontId::proportional(14.0),
        color,
    );
    resp.clicked()
}

fn kv(ui: &mut egui::Ui, key: &str, val: &str) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        key,
        FontId::proportional(12.0),
        MUTED,
    );
    ui.painter().text(
        egui::pos2(rect.right(), rect.center().y),
        egui::Align2::RIGHT_CENTER,
        val,
        FontId::monospace(12.0),
        TEXT2,
    );
}

fn swatch(ui: &mut egui::Ui, rgb: [u8; 3]) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    let c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    ui.painter().rect_filled(rect, CornerRadius::same(6), c);
    let ring = if resp.hovered() {
        Stroke::new(1.0, Color32::from_white_alpha(120))
    } else {
        Stroke::new(1.0, hairline())
    };
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(6), ring, egui::StrokeKind::Inside);
    resp
}

/// A two-tone chip: left half is the primary pick, right half the secondary.
fn duo_swatch(ui: &mut egui::Ui, a: [u8; 3], b: [u8; 3], active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(46.0, 24.0), Sense::click());
    let r = CornerRadius::same(6);
    let mid = rect.center().x;
    ui.painter().rect_filled(
        Rect::from_min_max(rect.min, egui::pos2(mid, rect.max.y)),
        r,
        Color32::from_rgb(a[0], a[1], a[2]),
    );
    ui.painter().rect_filled(
        Rect::from_min_max(egui::pos2(mid, rect.min.y), rect.max),
        r,
        Color32::from_rgb(b[0], b[1], b[2]),
    );
    let ring = if active {
        Stroke::new(1.5, accent())
    } else if resp.hovered() {
        Stroke::new(1.0, Color32::from_white_alpha(120))
    } else {
        Stroke::new(1.0, hairline())
    };
    ui.painter()
        .rect_stroke(rect, r, ring, egui::StrokeKind::Inside);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// Two-state switch for the numeric channel group.
fn segmented(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    segmented_w(ui, label, active, 56.0)
}

fn segmented_w(ui: &mut egui::Ui, label: &str, active: bool, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(6), raised());
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), Color32::from_white_alpha(6));
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.0),
        if active { TEXT } else { MUTED },
    );
    resp.clicked()
}

/// One colour channel: label, slider and an editable numeric field.
fn channel(ui: &mut egui::Ui, label: &str, value: &mut f32, max: f32, tint: Color32) -> bool {
    channel_w(ui, label, value, max, tint, 18.0, true)
}

fn channel_w(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    max: f32,
    tint: Color32,
    label_w: f32,
    mono: bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        let (lab, _) = ui.allocate_exact_size(Vec2::new(label_w, 22.0), Sense::hover());
        let font = if mono {
            FontId::monospace(11.0)
        } else {
            FontId::proportional(11.0)
        };
        ui.painter()
            .text(lab.left_center(), egui::Align2::LEFT_CENTER, label, font, MUTED);

        let slider_w = (ui.available_width() - 64.0).max(80.0);
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(slider_w, 22.0), Sense::click_and_drag());
        if (resp.clicked() || resp.dragged()) && resp.interact_pointer_pos().is_some() {
            let p = resp.interact_pointer_pos().unwrap();
            let t = ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            *value = (t * max).round();
            changed = true;
        }

        let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 4.0));
        ui.painter()
            .rect_filled(track, CornerRadius::same(2), raised());
        let t = (*value / max).clamp(0.0, 1.0);
        let fill = Rect::from_min_size(track.min, Vec2::new(track.width() * t, 4.0));
        ui.painter().rect_filled(fill, CornerRadius::same(2), tint);
        let knob = egui::pos2(track.left() + track.width() * t, track.center().y);
        ui.painter().circle_filled(knob, 6.0, Color32::WHITE);
        ui.painter()
            .circle_stroke(knob, 6.0, Stroke::new(1.0, Color32::from_black_alpha(90)));

        ui.add_space(10.0);
        let mut v = *value;
        let drag = ui.add(
            egui::DragValue::new(&mut v)
                .range(0.0..=max)
                .speed(1.0)
                .max_decimals(0),
        );
        if drag.changed() {
            *value = v;
            changed = true;
        }
    });
    ui.add_space(6.0);
    changed
}
// --- app --------------------------------------------------------------------

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(1000 / self.fps));

        // The capture thread owns onset detection; it needs the live setting.
        crate::audio::set_sensitivity(self.sens_ratio, self.sens_floor);

        // Everything time-based in this loop runs off one deadline. egui
        // repaints on every input event, so "once per call" is not a rate:
        // driving the smoother and the trace from the same wall clock is what
        // keeps both on real time.
        {
            let snap = crate::audio::current();
            let react = self.react();
            let step = Duration::from_secs_f32(1.0 / self.fps.max(1) as f32);
            let due = env_due(&mut self.env_next, Instant::now(), step);
            if due > 0 {
                // Real elapsed time, floored only against a zero interval. The
                // old 1 ms floor integrated several times the real time once
                // the repaint rate climbed past 1 kHz with the mouse moving —
                // the hits piled up, which is exactly the denser peaks.
                let dt = self.smooth_at.elapsed().as_secs_f32().clamp(1e-6, 0.25);
                self.smooth_at = Instant::now();
                self.smooth.update(&snap, dt, react);
                for _ in 0..due {
                    self.env.push_back([
                        self.start.elapsed().as_secs_f32(),
                        snap.level,
                        self.smooth.level_for(react),
                        self.smooth.pulse(),
                    ]);
                    while self.env.len() > ENV_LEN {
                        self.env.pop_front();
                    }
                }
            }
        }

        if self.start_hidden {
            // with_visible(false) is not always honoured for the first frame;
            // hide again once the window exists but keep the tray icon.
            self.start_hidden = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        if SHOW_REQUEST.swap(false, std::sync::atomic::Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            self.close_prompt = false;
            self.tray_hidden = false;
        }
        if QUIT_REQUEST.swap(false, std::sync::atomic::Ordering::Relaxed) {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        // A colour edit reaches the defaults file 400 ms after the last change:
        // the picker fires one change per pixel, and a write per frame would
        // thrash the disk for no benefit.
        if let Some(t) = self.color_dirty {
            if t.elapsed() >= Duration::from_millis(400) {
                self.color_dirty = None;
                self.persist();
            }
        }

        // Closing hides to the tray unless the user picked "close" in the prompt.
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            match self.remembered_close.as_deref() {
                Some("close") => {
                    self.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Some("tray") => {
                    self.tray_hidden = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
                _ => self.close_prompt = true,
            }
        }
        // Loopback capture only runs while a music mode is selected: there is no
        // reason to hold an audio session open for the rest of the app.
        let wants_audio = matches!(self.pick, Pick::Music(_));
        if wants_audio && !crate::audio::running() {
            crate::audio::start();
        } else if !wants_audio && crate::audio::running() {
            crate::audio::stop();
        }

        // A boot-time daemon may already own the controller; streaming from here
        // as well would interleave frames and make the strip stutter.
        if self.stream_recheck.elapsed() >= Duration::from_secs(2) {
            self.stream_recheck = Instant::now();
            self.stream_owned = !crate::ffi::stream_owner_present();
        }

        // The background thread is the only writer: no handover, so nothing can
        // jump, and the strip keeps running whether the window is up or not.
        crate::cli::set_stream_enabled(true);

    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let full = ui.available_rect_before_wrap();
        let rail_rect = Rect::from_min_size(full.min, Vec2::new(RAIL_W, full.height()));
        let main_rect = Rect::from_min_max(
            egui::pos2(full.min.x + RAIL_W, full.min.y),
            full.max,
        );

        ui.painter().rect_filled(full, CornerRadius::ZERO, bg());
        ui.painter().rect_filled(rail_rect, CornerRadius::ZERO, rail_bg());

        {
            let mut rail = ui.new_child(
                egui::UiBuilder::new().max_rect(rail_rect.shrink(16.0)),
            );
            rail.set_clip_rect(rail_rect);
            self.rail_body(&mut rail);
        }
        if self.close_prompt {
            self.close_dialog(ui.ctx());
        }

        // Crossfade between the two pages: the outgoing one drifts left and
        // fades, the incoming one rises into place. One curve, 180 ms.
        let t = ui.ctx().animate_value_with_time(
            egui::Id::new("page_fade"),
            if self.page == Page::Settings { 1.0 } else { 0.0 },
            0.18,
        );
        let content = main_rect.shrink(PAD);

        if t < 0.999 {
            let mut main = ui.new_child(
                egui::UiBuilder::new().max_rect(content.translate(Vec2::new(-36.0 * t, 0.0))),
            );
            main.set_clip_rect(main_rect);
            main.set_opacity(1.0 - t);
            self.main_body(&mut main);
        }
        if t > 0.001 {
            let mut settings = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(content.translate(Vec2::new(36.0 * (1.0 - t), 8.0 * (1.0 - t)))),
            );
            settings.set_clip_rect(main_rect);
            settings.set_opacity(t);
            self.settings_body(&mut settings);
        }
    }
}

impl App {
    fn close_dialog(&mut self, ctx: &egui::Context) {
        let has_tray = self.tray.is_some();
        egui::Window::new(tr("关闭 aura-rs", "Close aura-rs"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);
                ui.set_min_width(300.0);
                ui.label(
                    RichText::new(tr(
                        "灯效会随窗口一起停止。收进托盘可以继续播放。",
                        "Lighting stops with the window. Keeping it in the tray keeps the effect running.",
                    ))
                    .size(12.0)
                    .color(TEXT2),
                );
                ui.checkbox(
                    &mut self.remember_close,
                    tr("记住这个选择，不再提示", "Remember this choice"),
                );
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            has_tray,
                            egui::Button::new(RichText::new(tr("最小化到托盘", "Keep in tray")).size(13.0))
                                .min_size(Vec2::new(120.0, 32.0)),
                        )
                        .clicked()
                    {
                        self.close_prompt = false;
                        if self.remember_close {
                            self.remembered_close = Some("tray".into());
                            self.persist();
                        }
                        self.tray_hidden = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new(tr("直接关闭", "Close")).size(13.0))
                                .min_size(Vec2::new(96.0, 32.0)),
                        )
                        .clicked()
                    {
                        self.close_prompt = false;
                        if self.remember_close {
                            self.remembered_close = Some("close".into());
                            self.persist();
                        }
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new(tr("取消", "Cancel")).size(13.0))
                                .min_size(Vec2::new(72.0, 32.0)),
                        )
                        .clicked()
                    {
                        self.close_prompt = false;
                    }
                });
            });
    }

    fn settings_body(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("设置", "Settings")).size(22.0).color(TEXT));
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(tr("影响整个程序，写入 aura-rs.defaults.txt", "Applies to the whole app; written to aura-rs.defaults.txt"))
                .size(12.0)
                .color(MUTED),
        );
        ui.add_space(24.0);

        // The page is taller than most windows; without this the lower cards
        // (music capture, endpoints) are simply unreachable.
        egui::ScrollArea::vertical()
            .id_salt("settings_scroll")
            .auto_shrink([false, false])
            .max_height((ui.available_height() - 12.0).max(160.0))
            .show(ui, |ui| {
        egui::Frame::NONE
            .fill(card())
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());

                let mut auto = self.autostart;
                if ui
                    .checkbox(&mut auto, tr("开机自启（登录后在后台运行守护进程）", "Start at logon (run the daemon in the background)"))
                    .changed()
                {
                    let ok = crate::ffi::set_autostart(auto);
                    self.autostart = crate::ffi::autostart_enabled();
                    self.autostart_failed = !ok;
                }
                ui.add_space(4.0);
                if self.autostart_failed {
                    let reason = crate::ffi::AUTOSTART_ERROR
                        .lock()
                        .ok()
                        .and_then(|g| g.clone())
                        .unwrap_or_else(|| "未知原因".to_string());
                    ui.label(
                        RichText::new(format!("写入失败：{reason}"))
                            .size(11.0)
                            .color(Color32::from_rgb(0xe5, 0x48, 0x4d)),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(tr("可改用管理员运行 scripts\\install-daemon.ps1", "Or run scripts\\install-daemon.ps1 as administrator"))
                            .size(11.0)
                            .color(MUTED),
                    );
                } else {
                    ui.label(
                        RichText::new(
                            tr("只负责登录后拉起守护进程；LightingService 需要单独停用（见 scripts）。", "Only starts the daemon at logon; LightingService must be stopped separately (see scripts)."),
                        )
                        .size(11.0)
                        .color(MUTED),
                    );
                    if self.autostart {
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(format!("已生效：{}", crate::ffi::autostart_detail()))
                                .size(11.0)
                                .color(Color32::from_rgb(0x4c, 0xc3, 0x8a)),
                        );
                    }
                }

                // Both mechanisms live in one card: they answer the same
                // question — "start with Windows" — and a card boundary between
                // two checkboxes that belong together only made the page longer.
                ui.add_space(18.0);
                let mut boot = self.boot_start;
                if ui
                    .checkbox(
                        &mut boot,
                        tr(
                            "开机即启动（登录前，需要管理员）",
                            "Start at boot, before logon (needs admin)",
                        ),
                    )
                    .changed()
                {
                    let ok = crate::ffi::set_boot_start(boot);
                    self.boot_start = crate::ffi::boot_start_present();
                    self.boot_failed = !ok || self.boot_start != boot;
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr(
                        "这一项用 SYSTEM 身份在“开机时”触发，不等任何人登录；登录后界面会接管托盘但不再推帧，避免两个进程抢同一根灯带。",
                        "Runs as SYSTEM on the boot trigger, before anyone logs in. The tray app still starts at logon but stops streaming so the two never fight over the strip.",
                    ))
                    .size(11.0)
                    .color(MUTED),
                );
                if self.boot_failed {
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(tr(
                            "创建失败：需要以管理员身份运行本程序",
                            "Failed: run this program as administrator",
                        ))
                        .size(11.0)
                        .color(Color32::from_rgb(0xe5, 0x48, 0x4d)),
                    );
                }
            });

        ui.add_space(16.0);
        egui::Frame::NONE
            .fill(card())
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new(tr("灯珠数（按分区）", "LEDs per zone")).size(13.0).color(TEXT2));
                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr(
                        "ARGB 接口没有固件上报的颗数，各分区接的灯带可以不一样长，所以按分区分别设置。改完立刻生效，预览条会跟着变。",
                        "An ARGB header carries no LED count, so each zone is set on its own — the strips need not be the same length. Applied immediately, preview included.",
                    ))
                    .size(11.0)
                    .color(MUTED),
                );
                ui.add_space(14.0);
                let mut changed = false;
                for z in 0..config::ZONES {
                    let mut n = self.zone_leds[z] as f32;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{} {}", tr("分区", "Zone"), z))
                                .size(12.0)
                                .color(if z == self.zone_idx { accent() } else { TEXT2 }),
                        );
                        ui.add_space(12.0);
                        if ui
                            .add(egui::DragValue::new(&mut n).range(1.0..=64.0).speed(1.0))
                            .changed()
                        {
                            self.zone_leds[z] = (n as usize).max(1);
                            if z == self.zone_idx {
                                // The preview and the frame builder both read
                                // `leds`, so the selected zone has to push its
                                // count through or the window disagrees with
                                // the strip it is drawing.
                                self.leds = self.zone_leds[z];
                                self.sync_led_slots();
                            }
                            changed = true;
                        }
                        if z == self.zone_idx {
                            ui.add_space(10.0);
                            ui.label(RichText::new(tr("当前", "current")).size(11.0).color(accent()));
                        }
                    });
                }
                if changed {
                    self.persist();
                }
            });

        ui.add_space(16.0);
        egui::Frame::NONE
            .fill(card())
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new(tr("关于", "About")).size(12.0).color(MUTED));
                ui.add_space(8.0);
                kv(ui, tr("版本", "Version"), env!("CARGO_PKG_VERSION"));
                // The GUI never opens the controller — the background thread is
                // the only writer — so the firmware string has to come from
                // there, or this row shows a dash for the whole session.
                kv(ui, tr("固件", "Firmware"), &firmware_label());
                kv(ui, tr("主板", "Board"), &self.board);
                kv(ui, tr("控制器", "Controller"), "0B05:19AF");
            });

        ui.add_space(24.0);

        // --- music capture source -------------------------------------------
        egui::Frame::NONE
            .fill(card())
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new(tr("音乐采集", "Music capture")).size(13.0).color(TEXT2));
                ui.add_space(6.0);
                ui.label(
                    RichText::new(tr(
                        "音乐律动抓的是哪个播放设备。用 VoiceMeeter 一类别虚拟声卡时，要选音乐真正被送进的那个虚拟输入。",
                        "Which playback endpoint the music modes listen to. With a virtual mixer such as VoiceMeeter, pick the virtual input the music is actually routed into.",
                    ))
                    .size(11.0)
                    .color(MUTED),
                );
                ui.add_space(12.0);

                let mut pick: Option<Option<String>> = None;
                let current = self.audio_device.clone();
                if row(ui, tr("跟随系统默认", "System default"), current.is_none()).0 {
                    pick = Some(None);
                }
                for name in crate::audio::endpoints() {
                    let selected = current.as_deref() == Some(name.as_str());
                    if row(ui, &name, selected).0 {
                        pick = Some(Some(name.clone()));
                    }
                }
                if let Some(choice) = pick {
                    if choice != self.audio_device {
                        self.audio_device = choice.clone();
                        crate::audio::set_target(choice);
                        self.persist();
                    }
                }
            });

        ui.add_space(24.0);
        if ui
            .add(
                egui::Button::new(RichText::new(tr("返回", "Back")).size(14.0).color(TEXT))
                    .fill(raised())
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(96.0, 34.0)),
            )
            .clicked()
        {
            self.page = Page::Main;
        }
            });
    }

    fn rail_body(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        ui.horizontal(|ui| {
            ui.label(RichText::new("aura-rs").size(17.0).color(TEXT));
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                // The background thread owns the device, so the status reports
                // what it found rather than what the window managed to open.
                let (dot, label) = if crate::cli::has_device() {
                    (accent(), tr("直连", "Live"))
                } else {
                    (MUTED, tr("未连接", "No device"))
                };
                ui.label(RichText::new(label).size(11.0).color(MUTED));
                ui.add_space(2.0);
                ui.label(RichText::new("●").size(7.0).color(dot));
            });
        });

        ui.add_space(24.0);

        let mut pick: Option<Pick> = None;
        let mut selected_rect: Option<Rect> = None;
        let anims = Animation::names();
        let list_h = (ui.available_height() - 212.0).max(150.0);
        let mut fold = self.rail_fold;
        egui::ScrollArea::vertical()
            .id_salt("rail_scroll")
            .max_height(list_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                if fold_header(ui, tr("灯效", "Effects"), fold & 1 != 0) {
                    fold ^= 1;
                }
                if fold & 1 == 0 {
                    for (i, (_, zh, en)) in anims.iter().enumerate() {
                        let (hit, rect) = row(ui, tr(zh, en), self.pick == Pick::Anim(i));
                        if hit {
                            pick = Some(Pick::Anim(i));
                        }
                        if self.pick == Pick::Anim(i) {
                            selected_rect = Some(rect);
                        }
                    }
                }

                ui.add_space(12.0);
                if fold_header(ui, tr("音乐律动", "Music"), fold & 2 != 0) {
                    fold ^= 2;
                }
                if fold & 2 == 0 {
                    for (i, (_, zh, en)) in crate::music::names().iter().enumerate() {
                        let (hit, rect) = row(ui, tr(zh, en), self.pick == Pick::Music(i));
                        if hit {
                            pick = Some(Pick::Music(i));
                        }
                        if self.pick == Pick::Music(i) {
                            selected_rect = Some(rect);
                        }
                    }
                }

                // Bring the current selection into view once, on first show.
                if !self.scrolled {
                    if let Some(rect) = selected_rect {
                        ui.scroll_to_rect(rect, Some(Align::Center));
                        self.scrolled = true;
                    }
                }
            });
        if fold != self.rail_fold {
            self.rail_fold = fold;
            self.persist();
        }

        if let Some(p) = pick {
            if p != self.pick {
                self.pick = p;
                self.fw_sent = None;
                self.persist();
            }
            // Choosing an effect is an action on the main page; leaving the
            // user stranded in settings would hide the result of their click.
            self.page = Page::Main;
        }

        ui.add_space(24.0);
        section_label(ui, tr("硬件", "Hardware"));
        let count = match &self.link {
            Link::Direct { ctl, .. } => ctl.zones.len(),
            Link::ConfigOnly(_) => 4,
        };
        if zone_picker(ui, &mut self.zone_idx, count) {
            self.fw_sent = None;
            // Each zone has its own LED count, so switching zones has to bring
            // the preview and the per-LED overrides with it.
            self.leds = self.zone_leds[self.zone_idx.min(config::ZONES - 1)];
            self.sync_led_slots();
            self.persist();
        }
        kv(ui, tr("灯珠", "LEDs"), &format!("{}", self.leds));
        kv(ui, tr("固件", "Firmware"), &firmware_label());
        if !self.board.is_empty() {
            kv(ui, tr("主板", "Board"), &self.board);
        }
        ui.add_space(8.0);
        if let Some(idx) = theme_picker(ui, self.theme_idx) {
            self.theme_idx = idx;
            THEME.store(idx, std::sync::atomic::Ordering::Relaxed);
            install_style(ui.ctx());
            self.persist();
        }

        // Bottom-right corner of the rail.
        ui.add_space(10.0);
        if settings_row(ui, self.page == Page::Settings) {
            self.page = Page::Settings;
        }
    }

    fn main_body(&mut self, ui: &mut egui::Ui) {
        let status_h = 24.0;
        egui::ScrollArea::vertical()
            .id_salt("main_scroll")
            .max_height((ui.available_height() - status_h).max(120.0))
            .auto_shrink([false, false])
            .show(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        // --- top bar: language switch ----------------------------------------
        // --- top bar: whole-app settings --------------------------------------
        ui.horizontal(|ui| {
            // Top-aligned, not centred: with equal-height frames centring rounds
            // each one's offset independently and leaves a one-pixel step.
            ui.with_layout(egui::Layout::right_to_left(Align::Min), |ui| {
                // Two sibling blocks with identical framing, so the language
                // switch and the frame rate read as one row of equals.
                egui::Frame::NONE
                    .fill(card())
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_min_height(24.0);
                        ui.horizontal(|ui| {
                            if segmented_w(ui, "English", lang() == 1, 62.0) && lang() != 1 {
                                LANG.store(1, std::sync::atomic::Ordering::Relaxed);
                                self.persist();
                            }
                            ui.add_space(2.0);
                            if segmented_w(ui, "中文", lang() == 0, 46.0) && lang() != 0 {
                                LANG.store(0, std::sync::atomic::Ordering::Relaxed);
                                self.persist();
                            }
                        });
                    });
                ui.add_space(10.0);
                let mut fps = self.fps;
                egui::Frame::NONE
                    .fill(card())
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_min_height(24.0);
                        ui.horizontal(|ui| {
                            // The bar lays children out right-to-left, so the
                            // widgets go in reverse to read 帧率 60 120.
                            if segmented_w(ui, "120", fps == 120, 44.0) {
                                fps = 120;
                            }
                            ui.add_space(2.0);
                            if segmented_w(ui, "60", fps == 60, 40.0) {
                                fps = 60;
                            }
                            ui.add_space(6.0);
                            ui.label(RichText::new(tr("帧率", "FPS")).size(11.0).color(MUTED));
                        });
                    });
                if fps != self.fps {
                    self.fps = fps;
                    self.persist();
                }
            });
        });
        ui.add_space(8.0);

        // --- preview --------------------------------------------------------
        egui::Frame::NONE
            .fill(card())
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("预览", "Preview")).size(13.0).color(TEXT2));
                    if self.perled.iter().any(Option::is_some) {
                        ui.add_space(12.0);
                        if ui
                            .link(RichText::new(tr("全部用动画色", "All: animation colours")).size(11.0))
                            .clicked()
                        {
                            self.release_all_leds();
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(if lang() == 1 {
                                format!("{} LEDs · zone {}", self.leds, self.zone_idx)
                            } else {
                                format!("{} 颗 · 分区 {}", self.leds, self.zone_idx)
                            })
                                .size(11.0)
                                .color(MUTED),
                        );
                    });
                });
                ui.add_space(12.0);
                let frame = self.frame_colors();
                // A firmware effect owns the channel itself, so a click cannot be
                // honoured there — the strip stays a read-only preview.
                let editable = !matches!(self.pick, Pick::Fw(_));
                let pinned: Vec<bool> = self.perled.iter().map(Option::is_some).collect();
                self.last_frame = frame.clone();
                if let Some(i) = led_strip(ui, &frame, self.sel_led, &pinned, editable) {
                    self.select_led(i);
                }
                if editable {
                    ui.add_space(6.0);
                    let hint = match self.sel_led {
                        Some(i) if pinned.get(i).copied().unwrap_or(false) => {
                            if lang() == 1 {
                                format!("LED {i} lights in its own colour; the animation still drives it")
                            } else {
                                format!("第 {i} 颗用自己的颜色跑动画，其余按主色")
                            }
                        }
                        Some(i) => {
                            if lang() == 1 {
                                format!("LED {i} selected — pick a colour and it starts using it")
                            } else {
                                format!("已选中第 {i} 颗，改颜色后它就用这个颜色跑动画")
                            }
                        }
                        None => tr(
                            "点任意一颗换它的颜色，动画照旧",
                            "Click a LED to give it its own colour; the animation keeps running",
                        )
                        .to_string(),
                    };
                    ui.label(RichText::new(hint).size(11.0).color(MUTED));
                }
                if matches!(self.pick, Pick::Fw(_)) {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(tr("由控制器固件执行，上图为近似预览，不能逐颗调色", "Runs in the controller — approximate preview, no per-LED edit"))
                            .size(11.0)
                            .color(MUTED),
                    );
                }
                if matches!(self.pick, Pick::Music(_)) {
                    ui.add_space(8.0);
                    let snap = crate::audio::current();
                    let text = if let Some(e) = crate::audio::last_error() {
                        format!("{} {e}", tr("抓不到系统声音：", "Audio capture failed: "))
                    } else if !snap.live {
                        tr("正在等待系统声音…", "Waiting for system audio…").to_string()
                    } else {
                        let dev = crate::audio::active_name().unwrap_or_default();
                        let short: String = dev.chars().take(28).collect();
                        format!(
                            "{} {:.0}% → {:.0}% · {}",
                            tr("系统音量", "System level"),
                            snap.level * 100.0,
                            self.smooth.level_for(self.react()) * 100.0,
                            short
                        )
                    };
                    ui.label(RichText::new(text).size(11.0).color(MUTED));
                }
                if !self.stream_owned && !matches!(self.pick, Pick::Music(_)) {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(tr(
                            "开机守护进程正在驱动灯带；这里的改动会在 2 秒内热生效",
                            "The boot daemon owns the strip; changes here apply within 2 s",
                        ))
                        .size(11.0)
                        .color(MUTED),
                    );
                }
            });

        // --- spectrum (music modes only) -------------------------------------
        if matches!(self.pick, Pick::Music(_)) {
            let snap_now = crate::audio::current();
            let before = (
                self.spec_mode,
                self.kick,
                (self.level_smooth * 100.0) as u32,
                (self.kick_smooth * 100.0) as u32,
                (self.sens_ratio * 100.0) as u32,
                (self.sens_floor * 100.0) as u32,
                self.detector,
            );

            // --- spectrum: the picture only ---------------------------------
            ui.add_space(16.0);
            spectrum_panel(
                ui,
                &snap_now,
                self.leds,
                [self.color, self.color2],
                &mut self.spec_mode,
            );

            // --- band map ---------------------------------------------------
            // Which slice of the spectrum each LED owns. Its own card: the
            // spectrum card answers "what is playing", this one answers "which
            // LED cares about which part of it".
            ui.add_space(16.0);
            egui::Frame::NONE
                .fill(card())
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(20))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("频段映射", "Band map")).size(13.0).color(TEXT2));
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(tr(
                                "拖动圆点，决定每颗灯珠听哪段频率",
                                "Drag a dot to pick the band each LED listens to",
                            ))
                            .size(11.0)
                            .color(MUTED),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(tr("恢复线性", "Reset")).size(11.0).color(TEXT2),
                                    )
                                    .fill(raised())
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(64.0, 22.0)),
                                )
                                .clicked()
                            {
                                for (i, b) in self.band_map.iter_mut().enumerate() {
                                    *b = crate::music::default_band(i, self.leds);
                                }
                                self.persist();
                            }
                        });
                    });
                    ui.add_space(10.0);
                    if band_map_editor(ui, &mut self.band_map) {
                        self.persist();
                    }
                });

            // --- follow animation ------------------------------------------
            // Everything about *how* the lights follow, in one card: the hit
            // layer, the detector, both smoothing pairs, and the envelope that
            // shows what they are doing. The spectrum card keeps only the
            // picture, because "what am I listening to" and "how should the
            // lights react" are two different questions.
            ui.add_space(16.0);
            let pulse = self.smooth.pulse();
            let flux = snap_now.odf;
            let threshold = snap_now.gate;
            egui::Frame::NONE
                .fill(card())
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(20))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("跟随动画", "Follow animation")).size(13.0).color(TEXT2));
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(tr(
                                "检测、叠加、平滑——亮度怎么跟着音乐走",
                                "Detect, layer, smooth — how the lights follow the music",
                            ))
                            .size(11.0)
                            .color(MUTED),
                        );
                    });
                    ui.add_space(12.0);

                    // A checkbox, not a mode switch: the hit rides on top of the
                    // loudness instead of replacing it.
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.kick, tr("鼓点叠加", "Add hits"));
                        if self.kick {
                            // Live hit strength, so the sliders can be judged
                            // by eye.
                            ui.add_space(8.0);
                            let (r, _) =
                                ui.allocate_exact_size(Vec2::new(6.0, 14.0), Sense::hover());
                            let h = r.height() * pulse.clamp(0.0, 1.0);
                            ui.painter().rect_filled(r, CornerRadius::same(2), raised());
                            ui.painter().rect_filled(
                                Rect::from_min_max(
                                    egui::pos2(r.left(), r.bottom() - h),
                                    egui::pos2(r.right(), r.bottom()),
                                ),
                                CornerRadius::same(2),
                                accent(),
                            );
                            // The number the slider is really tuning: what the
                            // detector measures this frame against what it
                            // needs to fire.
                            ui.add_space(10.0);
                            let hitting = flux >= threshold;
                            ui.label(
                                RichText::new(format!("{flux:.2} / {threshold:.2}"))
                                    .size(11.0)
                                    .color(if hitting { accent() } else { MUTED }),
                            );
                        }
                    });

                    ui.add_space(10.0);
                    // Which onset function runs. All three feed the same gate,
                    // so the sliders stay calibrated — this only changes what
                    // counts as a hit.
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("检测算法", "Detector")).size(11.0).color(MUTED));
                        ui.add_space(10.0);
                        for (i, (zh, en)) in [
                            ("频谱通量", "SuperFlux"),
                            ("能量", "Energy"),
                            ("低频", "Low band"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if segmented(ui, tr(zh, en), self.detector == i as u8) {
                                self.detector = i as u8;
                                crate::audio::set_detector(self.detector);
                            }
                            ui.add_space(2.0);
                        }
                    });

                    ui.add_space(10.0);
                    // set_width sets the *content* width; the frame adds
                    // BLOCK_PAD on each side.
                    let block_w = (ui.available_width() - 2.0 * BLOCK_PAD).max(210.0);
                    slider_block(
                        ui,
                        tr("鼓点识别调节", "Onset detection"),
                        &mut [
                            (tr("识别灵敏度", "Sensitivity"), &mut self.sens_ratio),
                            (tr("算法灵敏度", "Algorithm"), &mut self.sens_floor),
                        ],
                        block_w,
                    );
                    ui.add_space(10.0);
                    slider_block(
                        ui,
                        tr("跟随平滑度调节", "Follow smoothing"),
                        &mut [
                            (tr("音量", "Level"), &mut self.level_smooth),
                            (tr("鼓点", "Hit"), &mut self.kick_smooth),
                        ],
                        block_w,
                    );

                    ui.add_space(12.0);
                    envelope_plot(
                        ui,
                        &self.env,
                        [self.color, self.color2],
                        ENV_LEN as f32 / self.fps.max(1) as f32,
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        for (zh, en, c) in [
                            ("原始", "Raw", Color32::from_white_alpha(90)),
                            ("跟随", "Tracked", Color32::from_rgb(self.color.r, self.color.g, self.color.b)),
                            ("鼓点", "Hit", Color32::from_rgb(self.color2.r, self.color2.g, self.color2.b)),
                        ] {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(14.0, 3.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(1), c);
                            ui.add_space(4.0);
                            ui.label(RichText::new(tr(zh, en)).size(10.0).color(MUTED));
                            ui.add_space(12.0);
                        }
                    });
                });

            let after = (
                self.spec_mode,
                self.kick,
                (self.level_smooth * 100.0) as u32,
                (self.kick_smooth * 100.0) as u32,
                (self.sens_ratio * 100.0) as u32,
                (self.sens_floor * 100.0) as u32,
                self.detector,
            );
            if before != after {
                self.persist();
            }
        }

        ui.add_space(16.0);

        // --- music palettes -------------------------------------------------
        egui::Frame::NONE
            .fill(card())
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("音乐配色", "Music palettes")).size(13.0).color(TEXT2));
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(tr(
                            "低饱和的双色组合，长时间看不刺眼",
                            "Low-saturation duotones that stay easy on the eyes",
                        ))
                        .size(11.0)
                        .color(MUTED),
                    );
                });
                ui.add_space(12.0);
                let mut chosen: Option<([u8; 3], [u8; 3])> = None;
                ui.horizontal_wrapped(|ui| {
                    for (_, _, a, b) in MUSIC_PRESETS {
                        let active = self.color.r == a[0]
                            && self.color.g == a[1]
                            && self.color.b == a[2]
                            && self.color2.r == b[0]
                            && self.color2.g == b[1]
                            && self.color2.b == b[2];
                        if duo_swatch(ui, a, b, active) {
                            chosen = Some((a, b));
                        }
                        ui.add_space(6.0);
                    }
                });
                if let Some((a, b)) = chosen {
                    self.color = Rgb::new(a[0], a[1], a[2]);
                    self.color2 = Rgb::new(b[0], b[1], b[2]);
                    // Keep the HSV picker in step, or the next drag snaps back
                    // to the colour it showed before the preset was applied.
                    let (h, s, v) = self.color.to_hsv();
                    self.hue = h;
                    self.sat = s;
                    self.val = v;
                    self.hex_buf = format!("{:02X}{:02X}{:02X}", a[0], a[1], a[2]);
                    self.persist();
                }
            });

        ui.add_space(16.0);

        // --- colour ---------------------------------------------------------
        egui::Frame::NONE
            .fill(card())
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("颜色", "Colour")).size(13.0).color(TEXT2));
                    if let Some(i) = self.sel_led {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(format!("{} {}", tr("灯珠", "LED"), i))
                                .size(12.0)
                                .color(accent()),
                        );
                        if self.perled.get(i).copied().flatten().is_some() {
                            ui.add_space(10.0);
                            if ui
                                .link(RichText::new(tr("用动画色", "Use animation colour")).size(11.0))
                                .clicked()
                            {
                                self.release_led();
                            }
                        }
                    } else if self.two_color() {
                        ui.add_space(12.0);
                        if segmented(ui, tr("主色", "Primary"), !self.editing_alt) {
                            self.select_alt(false);
                        }
                        ui.add_space(2.0);
                        if segmented(ui, tr("副色", "Secondary"), self.editing_alt) {
                            self.select_alt(true);
                        }
                    } else if self.is_aurora() {
                        ui.add_space(12.0);
                        ui.label(RichText::new(tr("配色", "Palette")).size(11.0).color(MUTED));
                        ui.add_space(8.0);
                        for (i, (zh, en, _, _)) in AURORA.iter().enumerate() {
                            if segmented(ui, tr(zh, en), self.aurora_scheme as usize == i) {
                                self.aurora_scheme = i as u8;
                                self.persist();
                            }
                            ui.add_space(2.0);
                        }
                    }
                    if self.sel_led.is_none() && !self.uses_color() {
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(tr("该灯效自带配色，基础色不参与", "This effect brings its own colours"))
                                    .size(11.0)
                                    .color(MUTED),
                            );
                        });
                    }
                });
                ui.add_space(12.0);

                let mut moved = false;
                ui.horizontal_top(|ui| {
                    moved |= sv_canvas(ui, self.hue, &mut self.sat, &mut self.val);
                    ui.add_space(16.0);
                    moved |= hue_rail(ui, &mut self.hue);
                    ui.add_space(20.0);

                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());

                        // current colour + hex
                        ui.horizontal(|ui| {
                            let (chip, _) =
                                ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                            let shown = self.active_color();
                            let col = Color32::from_rgb(shown.r, shown.g, shown.b);
                            ui.painter().rect_filled(chip, CornerRadius::same(10), col);
                            ui.painter().rect_stroke(
                                chip,
                                CornerRadius::same(10),
                                Stroke::new(1.0, hairline()),
                                egui::StrokeKind::Inside,
                            );
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                ui.label(RichText::new(tr("十六进制", "Hex")).size(11.0).color(MUTED));
                                ui.add_space(4.0);
                                let edit = ui.add(
                                    egui::TextEdit::singleline(&mut self.hex_buf)
                                        .desired_width(104.0)
                                        .font(FontId::monospace(13.0)),
                                );
                                if edit.changed() {
                                    if let Some(c) = Rgb::parse(&self.hex_buf) {
                                        let (h, s, v) = c.to_hsv();
                                        // Route through store_color so the hex
                                        // field edits the LED (or the secondary
                                        // colour) instead of always the primary.
                                        self.store_color(c);
                                        self.hue = h;
                                        self.sat = s;
                                        self.val = v;
                                    }
                                }
                            });
                        });

                        ui.add_space(16.0);

                        // RGB / HSV switch
                        ui.horizontal(|ui| {
                            if segmented(ui, "RGB", self.chan == Chan::Rgb) {
                                self.chan = Chan::Rgb;
                            }
                            ui.add_space(2.0);
                            if segmented(ui, "HSV", self.chan == Chan::Hsv) {
                                self.chan = Chan::Hsv;
                            }
                        });
                        ui.add_space(10.0);

                        match self.chan {
                            Chan::Rgb => {
                                // Read the colour the picker is actually pointed
                                // at: an LED in per-LED mode, the secondary
                                // colour on that tab, the primary otherwise.
                                let base = self.active_color();
                                let (mut r, mut g, mut b) = (
                                    base.r as f32,
                                    base.g as f32,
                                    base.b as f32,
                                );
                                let mut hit = false;
                                hit |= channel(ui, "R", &mut r, 255.0, Color32::from_rgb(0xd0, 0x4a, 0x4a));
                                hit |= channel(ui, "G", &mut g, 255.0, Color32::from_rgb(0x3f, 0xa5, 0x6b));
                                hit |= channel(ui, "B", &mut b, 255.0, Color32::from_rgb(0x4a, 0x7d, 0xd0));
                                if hit {
                                    self.set_color(Rgb::new(
                                        r as u8,
                                        g as u8,
                                        b as u8,
                                    ));
                                }
                            }
                            Chan::Hsv => {
                                let (mut h, mut s, mut v) =
                                    (self.hue, self.sat * 100.0, self.val * 100.0);
                                let hc = Rgb::from_hsv(h, 1.0, 1.0);
                                let mut hit = false;
                                hit |= channel(ui, "H", &mut h, 359.0, Color32::from_rgb(hc.r, hc.g, hc.b));
                                hit |= channel(ui, "S", &mut s, 100.0, Color32::from_rgb(0x6b, 0x74, 0x8a));
                                hit |= channel(ui, "V", &mut v, 100.0, Color32::from_rgb(0xa3, 0xa9, 0xb8));
                                if hit {
                                    self.set_color(Rgb::from_hsv(h, s / 100.0, v / 100.0));
                                }
                            }
                        }

                        ui.add_space(16.0);
                        // Saved colours, above the built-in row: click applies,
                        // right click forgets.
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr("自定义", "Saved")).size(11.0).color(MUTED));
                            ui.add_space(10.0);
                            let saved = self.presets.clone();
                            let mut drop: Option<usize> = None;
                            for (idx, c) in saved.iter().enumerate() {
                                let resp = swatch(ui, [c.r, c.g, c.b]);
                                if resp.clicked() {
                                    self.set_color(*c);
                                }
                                if resp.secondary_clicked() {
                                    drop = Some(idx);
                                }
                                ui.add_space(6.0);
                            }
                            if let Some(i) = drop {
                                self.presets.remove(i);
                                self.persist();
                            }
                            if saved.len() < MAX_PRESETS {
                                let add = egui::Button::new(
                                    RichText::new("+").size(14.0).color(MUTED),
                                )
                                .fill(raised())
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::splat(24.0));
                                if ui.add(add).on_hover_text(tr(
                                    "保存当前颜色",
                                    "Save current colour",
                                )).clicked()
                                {
                                    let c = self.active_color();
                                    self.presets.push(c);
                                    self.persist();
                                }
                            }
                        });
                        ui.add_space(16.0);
                        ui.label(RichText::new(tr("常用", "Presets")).size(11.0).color(MUTED));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            for sw in SWATCHES {
                                if swatch(ui, sw).clicked() {
                                    self.set_color(Rgb::new(sw[0], sw[1], sw[2]));
                                }
                                ui.add_space(6.0);
                            }
                        });
                    });
                });

                if moved {
                    self.set_color(Rgb::from_hsv(self.hue, self.sat, self.val));
                }
            });

        ui.add_space(16.0);
        // --- modifiers -------------------------------------------------------
        egui::Frame::NONE
            .fill(card())
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new(tr("调节", "Adjust")).size(13.0).color(TEXT2));
                ui.add_space(12.0);

                let mut tuned = false;
                let mut sat_pct = self.sat_scale * 100.0;
                let mut bright_pct = self.bright * 100.0;
                let mut speed_pct = self.speed * 100.0;

                // A firmware effect runs inside the controller: it never sees
                // these values, so the controls are shown disabled rather than
                // pretending to work.
                let is_fw = matches!(self.pick, Pick::Fw(_));
                ui.add_enabled_ui(!is_fw, |ui| {
                    tuned |= channel_w(ui, tr("饱和", "Sat"), &mut sat_pct, 100.0, Color32::from_rgb(0x6b, 0x74, 0x8a), 30.0, false);
                    tuned |= channel_w(ui, tr("明度", "Bright"), &mut bright_pct, 100.0, Color32::from_rgb(0xa3, 0xa9, 0xb8), 30.0, false);
                    tuned |= channel_w(ui, tr("速度", "Speed"), &mut speed_pct, 400.0, Color32::from_rgb(0x5e, 0xa8, 0xff), 30.0, false);
                });
                if is_fw {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr("固件效果在控制器内运行，这三项对它不生效", "Firmware effects run on the controller; these do not apply"))
                            .size(11.0)
                            .color(MUTED),
                    );
                }

                if tuned {
                    self.sat_scale = (sat_pct / 100.0).clamp(0.0, 1.0);
                    self.bright = (bright_pct / 100.0).clamp(0.0, 1.0);
                    self.speed = (speed_pct / 100.0).clamp(0.1, 4.0);
                    self.persist();
                }
            });

        ui.add_space(12.0);
        ui.add_space(16.0);

            });

        ui.add_space(8.0);

        // --- status ---------------------------------------------------------
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 16.0),
            Sense::hover(),
        );
        ui.painter().text(
            egui::pos2(rect.left(), rect.center().y),
            egui::Align2::LEFT_CENTER,
            self.report_line(),
            FontId::monospace(11.0),
            MUTED,
        );
        let right = match &self.link {
            Link::Direct { .. } => format!("{} fps", self.fps),
            Link::ConfigOnly(e) => format!("已写入设置 · {e}"),
        };
        ui.painter().text(
            egui::pos2(rect.right(), rect.center().y),
            egui::Align2::RIGHT_CENTER,
            right,
            FontId::proportional(11.0),
            MUTED,
        );
    }
}

/// Set by `--tray`: start with the window hidden, reachable from the tray icon.
pub static START_HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn launch() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        // glow keeps the process far smaller than the default wgpu/D3D12 path:
        // a background lighting app should not hold a graphics heap of hundreds
        // of megabytes.
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 760.0])
            .with_min_inner_size([900.0, 640.0])
            .with_icon(app_icon())
            .with_visible(!START_HIDDEN.load(std::sync::atomic::Ordering::Relaxed))
            .with_title("aura-rs"),
        ..Default::default()
    };
    eframe::run_native(
        "aura-rs",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}








