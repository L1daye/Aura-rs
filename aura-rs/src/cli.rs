//! aura-rs — a from-scratch Rust reimplementation of the ASUS Aura lighting
//! control stack for the USB Aura controller (`0B05:19AF`).
//!
//! It speaks the controller's HID protocol directly, so it works with the
//! vendor service stopped and does not need any ASUS component installed.

use crate::config::{load as load_defaults, save as save_defaults};
use crate::{device, ffi, fx, hid, proto};

use clap::{Parser, Subcommand};
use device::{AuraController, Rgb, ZoneKind};
use fx::Animation;
use proto::Effect;
use std::time::{Duration, Instant};

#[derive(Parser)]
#[command(name = "aura-rs", about = "ASUS Aura lighting control, reimplemented in Rust")]
struct Cli {
    /// Restrict to a specific product ID (hex, e.g. 19af).
    #[arg(long, global = true)]
    pid: Option<String>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List every HID device that looks like an Aura controller.
    List,
    /// Dump firmware, capability table and the derived zone layout.
    Info,
    /// Query the firmware string only.
    Firmware,
    /// Remember which zone and LED count to use by default.
    Use {
        /// Zone index from `aura-rs info`.
        zone: Option<usize>,
        /// LED count of the strip wired to that zone.
        #[arg(long)]
        leds: Option<usize>,
    },
    /// Choose the animation the daemon plays (persisted, hot-reloaded).
    Anim {
        /// Animation name; omit to show the current one.
        name: Option<String>,
        /// Base colour for animations that take one.
        #[arg(long, value_parser = parse_color)]
        color: Option<Rgb>,
    },
    /// Run forever, streaming the configured animation.
    Daemon {
        #[arg(long, default_value_t = 60)]
        fps: u64,
        /// Use this defaults file instead of the per-user one. Needed when the
        /// daemon runs as SYSTEM at boot, where LOCALAPPDATA is not the user's.
        #[arg(long)]
        config: Option<String>,
    },
    /// Paint every LED of a zone with one colour.
    Static {
        #[arg(value_parser = parse_color)]
        color: Rgb,
        #[arg(long)]
        zone: Option<usize>,
        /// Override the LED count (needed for ARGB strips).
        #[arg(long)]
        leds: Option<usize>,
    },
    /// Send an explicit per-LED colour list.
    Direct {
        /// Comma separated colours, e.g. ff0000,00ff00,0000ff
        #[arg(value_delimiter = ',', value_parser = parse_color)]
        colors: Vec<Rgb>,
        #[arg(long)]
        zone: Option<usize>,
    },
    /// Ask the controller firmware to run a built-in effect.
    Effect {
        /// Effect name (see `aura-rs effects`).
        name: String,
        #[arg(long, default_value = "ffffff", value_parser = parse_color)]
        color: Rgb,
        #[arg(long)]
        zone: Option<usize>,
    },
    /// Turn everything off.
    Off,
    /// Stream a software animation frame by frame.
    Demo {
        /// Animation name: rainbow, breathing, chase, comet, pulse, spectrum-cycle.
        name: String,
        #[arg(long, default_value = "ff0000", value_parser = parse_color)]
        color: Rgb,
        #[arg(long)]
        zone: Option<usize>,
        #[arg(long, default_value_t = 8)]
        secs: u64,
        #[arg(long)]
        leds: Option<usize>,
        #[arg(long, default_value_t = 60)]
        fps: u64,
    },
    /// Inspect or change the per-user autostart entry.
    Autostart {
        /// on | off; omit to print the current state.
        state: Option<String>,
    },
    /// List the effect and animation names understood by the CLI.
    Effects,
    /// Light one LED at a time to find out whether the channel is really
    /// addressable and how many LEDs it carries.
    Walk {
        #[arg(long)]
        zone: Option<usize>,
        #[arg(long, default_value_t = 30)]
        leds: usize,
        #[arg(long, default_value_t = 400)]
        hold: u64,
    },
    /// Blink one zone repeatedly so you can see which physical LEDs it drives.
    Blink {
        #[arg(long)]
        zone: Option<usize>,
        #[arg(long)]
        leds: Option<usize>,
        #[arg(long, default_value_t = 5)]
        times: u32,
        #[arg(long, default_value = "ffffff", value_parser = parse_color)]
        color: Rgb,
    },
}

fn parse_color(s: &str) -> Result<Rgb, String> {
    Rgb::parse(s).ok_or_else(|| format!("invalid colour '{s}' (expected RRGGBB)"))
}

// ---------------------------------------------------------------------------

/// Software animation name, or `fw:<name>` for a controller-side effect.
fn valid_effect_name(name: &str) -> bool {
    match name.strip_prefix("fw:") {
        Some(rest) => Effect::from_name(rest).is_some(),
        None => Animation::parse(name, Rgb::new(255, 255, 255)).is_some(),
    }
}

fn find_controller(pid: Option<&str>) -> Result<AuraController, String> {
    let wanted: Option<u16> = match pid {
        Some(p) => Some(
            u16::from_str_radix(p.trim_start_matches("0x"), 16).map_err(|e| e.to_string())?,
        ),
        None => None,
    };
    let mut candidates: Vec<_> = hid::enumerate()
        .into_iter()
        .filter(|d| d.vendor_id == 0x0B05)
        .filter(|d| wanted.map_or(true, |w| d.product_id == w))
        .collect();

    if candidates.is_empty() {
        return Err("no ASUS Aura HID interface found (vendor 0B05)".into());
    }
    // The LED interface is the one that carries 65-byte reports.
    candidates.sort_by_key(|d| (d.output_report_len != 65) as u8);
    let dev = candidates.remove(0);
    AuraController::open(dev)
}

/// Resolve the zone: explicit flag → saved default → first addressable → 0.
fn resolve_zone(ctl: &AuraController, flag: Option<usize>) -> Result<usize, String> {
    let idx = flag
        .or_else(|| load_defaults().zone)
        .or_else(|| ctl.zones.iter().position(|z| z.kind == ZoneKind::Addressable))
        .unwrap_or(0);
    if idx >= ctl.zones.len() {
        return Err(format!("zone {idx} does not exist (see `aura-rs info`)"));
    }
    Ok(idx)
}

fn resolve_leds(ctl: &AuraController, zone: usize, flag: Option<usize>) -> usize {
    let z = &ctl.zones[zone];
    match z.kind {
        // A board zone has a fixed, firmware-declared LED count: pushing more
        // than that shifts the offsets the controller expects.
        ZoneKind::Fixed => flag.unwrap_or(z.leds as usize).min(z.leds as usize),
        // An ARGB header has no idea what is wired to it, so the per-zone
        // count wins, then the old single-count setting, then a guess.
        ZoneKind::Addressable => flag
            .or_else(|| {
                let d = load_defaults();
                d.zone_leds()[zone.min(crate::config::ZONES - 1)].or(d.leds)
            })
            .unwrap_or(30),
    }
}

pub fn entry() -> i32 {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let pid = cli.pid.clone();

    match cli.cmd {
        Cmd::List => {
            for d in hid::enumerate() {
                if d.vendor_id != 0x0B05 {
                    continue;
                }
                if let Some(w) = pid.as_deref() {
                    let w = u16::from_str_radix(w.trim_start_matches("0x"), 16)
                        .map_err(|e| e.to_string())?;
                    if d.product_id != w {
                        continue;
                    }
                }
                println!(
                    "{:04X}:{:04X}  usage={:04X}:{:04X}  out={:>2} in={:>2}  {}{}",
                    d.vendor_id,
                    d.product_id,
                    d.usage_page,
                    d.usage,
                    d.output_report_len,
                    d.input_report_len,
                    d.product,
                    if d.serial.is_empty() {
                        String::new()
                    } else {
                        format!(" [{}]", d.serial)
                    }
                );
                println!("      {}", d.path);
            }
            return Ok(());
        }
        Cmd::Autostart { state } => {
            match state.as_deref() {
                None => println!(
                    "autostart = {}",
                    if crate::ffi::autostart_enabled() { "on" } else { "off" }
                ),
                Some("on") | Some("enable") => {
                    let ok = crate::ffi::set_autostart(true);
                    println!("set on -> {ok}");
                    if let Ok(g) = ffi::AUTOSTART_ERROR.lock() { if let Some(m) = g.as_deref() { println!("reason: {m}"); } }
                    println!("readback = {}", crate::ffi::autostart_enabled());
                }
                Some("off") | Some("disable") => {
                    let ok = crate::ffi::set_autostart(false);
                    println!("set off -> {ok}");
                    if let Ok(g) = ffi::AUTOSTART_ERROR.lock() { if let Some(m) = g.as_deref() { println!("reason: {m}"); } }
                    println!("readback = {}", crate::ffi::autostart_enabled());
                }
                Some(other) => return Err(format!("unknown state '{other}' (on|off)")),
            }
            return Ok(());
        }
        Cmd::Effects => {
            println!("firmware effects (sent via 0x35/0x36):");
            for (name, e) in Effect::all() {
                println!("  {:<28} 0x{:02X}", name, *e as u8);
            }
            println!("\nsoftware animations (streamed via 0x40):");
            for (id, label, _) in Animation::names() {
                println!("  {:<18} {}", id, label);
            }
            println!("\nset one with `aura anim <name>`, or a firmware effect with `aura anim fw:<name>`");
            return Ok(());
        }
        Cmd::Use { zone, leds } => {
            let mut d = load_defaults();
            if zone.is_none() && leds.is_none() {
                println!(
                    "zone={} leds={}",
                    d.zone.map(|v| v.to_string()).unwrap_or_else(|| "auto".into()),
                    d.leds.map(|v| v.to_string()).unwrap_or_else(|| "auto".into())
                );
                return Ok(());
            }
            if zone.is_some() {
                d.zone = zone;
            }
            if leds.is_some() {
                d.leds = leds;
            }
            return save_defaults(&d).map(|p| println!("defaults saved to {}", p.display()));
        }
        Cmd::Anim { name, color } => {
            let mut d = load_defaults();
            if name.is_none() && color.is_none() {
                println!(
                    "anim={} color={}",
                    d.anim.unwrap_or_else(|| "none".into()),
                    d.color.unwrap_or_else(|| "none".into())
                );
                return Ok(());
            }
            if let Some(n) = name {
                if !valid_effect_name(&n) {
                    return Err(format!("unknown effect '{n}' (try `aura effects`)"));
                }
                d.anim = Some(n);
            }
            if let Some(c) = color {
                d.color = Some(format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b));
            }
            return save_defaults(&d).map(|p| println!("defaults saved to {}", p.display()));
        }
        Cmd::Daemon { fps, config } => {
            if let Some(path) = config {
                std::env::set_var("AURA_CONFIG", path);
            }
            return run_daemon(fps);
        }
        _ => {}
    }

    let mut ctl = find_controller(pid.as_deref())?;

    match cli.cmd {
        Cmd::List | Cmd::Effects | Cmd::Use { .. } | Cmd::Anim { .. } | Cmd::Daemon { .. }
        | Cmd::Autostart { .. } => unreachable!(),
        Cmd::Firmware => {
            println!("firmware: {}", ctl.firmware);
        }
        Cmd::Info => {
            let defaults = load_defaults();
            println!(
                "controller  : {:04X}:{:04X}",
                ctl.device().vendor_id,
                ctl.device().product_id
            );
            println!("product     : {}", ctl.device().product);
            println!("path        : {}", ctl.device().path);
            println!(
                "report size : out={} in={}",
                ctl.device().output_report_len,
                ctl.device().input_report_len
            );
            println!(
                "firmware    : {}",
                if ctl.firmware.is_empty() {
                    "<no reply>"
                } else {
                    &ctl.firmware
                }
            );
            println!("capabilities:");
            println!(
                "  mainboard LEDs   : {}\n  RGB headers      : {}\n  ARGB headers     : {}",
                ctl.config.mainboard_leds(),
                ctl.config.rgb_headers(),
                ctl.config.argb_headers()
            );
            println!("config table (60 bytes):");
            print!("{}", ctl.config.dump());
            println!(
                "zones:                          (default zone: {})",
                defaults
                    .zone
                    .map(|z| z.to_string())
                    .unwrap_or_else(|| "auto".into())
            );
            for z in &ctl.zones {
                let mark = if Some(z.index) == defaults.zone { "*" } else { " " };
                println!(
                    "{mark} [{}] {:<46} kind={:?} effect_ch={} direct_ch={:#04X} leds={}",
                    z.index, z.name, z.kind, z.effect_channel, z.direct_channel, z.leds
                );
            }
            if let Some(n) = defaults.leds {
                println!("default strip length: {n} LEDs");
            }
        }
        Cmd::Static { color, zone, leds } => {
            let zi = resolve_zone(&ctl, zone)?;
            let z = ctl.zones[zi].clone();
            let n = resolve_leds(&ctl, zi, leds);
            ctl.send_direct(&z, &vec![color; n])
                .map_err(|e| e.to_string())?;
            ctl.commit().map_err(|e| e.to_string())?;
            println!(
                "zone {zi}: {n} LEDs -> #{:02X}{:02X}{:02X}",
                color.r, color.g, color.b
            );
        }
        Cmd::Direct { colors, zone } => {
            let zi = resolve_zone(&ctl, zone)?;
            let z = ctl.zones[zi].clone();
            ctl.send_direct(&z, &colors).map_err(|e| e.to_string())?;
            ctl.commit().map_err(|e| e.to_string())?;
            println!("zone {zi}: pushed {} LEDs", colors.len());
        }
        Cmd::Effect { name, color, zone } => {
            let zi = resolve_zone(&ctl, zone)?;
            let z = ctl.zones[zi].clone();
            let e = Effect::from_name(&name).ok_or_else(|| format!("unknown effect '{name}'"))?;
            let n = resolve_leds(&ctl, zi, None);
            ctl.send_effect(&z, e, color, n).map_err(|e| e.to_string())?;
            println!("zone {zi}: firmware effect '{name}' (0x{:02X})", e as u8);
        }
        Cmd::Off => {
            let zones = ctl.zones.clone();
            for z in &zones {
                let n = resolve_leds(&ctl, z.index, None);
                ctl.send_direct(z, &vec![Rgb::new(0, 0, 0); n])
                    .map_err(|e| e.to_string())?;
            }
            ctl.commit().map_err(|e| e.to_string())?;
            println!("all zones off");
        }
        Cmd::Walk { zone, leds, hold } => {
            let zi = resolve_zone(&ctl, zone)?;
            let z = ctl.zones[zi].clone();
            let mut buffer = vec![Rgb::new(0, 0, 0); leds];
            println!("walking {leds} LEDs on zone {zi} — 只有一颗应该亮");
            for i in 0..leds {
                for c in buffer.iter_mut() {
                    *c = Rgb::new(0, 0, 0);
                }
                buffer[i] = Rgb::new(255, 255, 255);
                ctl.send_direct(&z, &buffer).map_err(|e| e.to_string())?;
                println!("  LED {i}");
                std::thread::sleep(Duration::from_millis(hold));
            }
            ctl.send_direct(&z, &vec![Rgb::new(0, 0, 0); leds])
                .map_err(|e| e.to_string())?;
        }
        Cmd::Blink { zone, leds, times, color } => {
            let zi = resolve_zone(&ctl, zone)?;
            let z = ctl.zones[zi].clone();
            let n = resolve_leds(&ctl, zi, leds);
            let dark = vec![Rgb::new(0, 0, 0); n];
            let lit = vec![color; n];
            println!("blinking zone {zi} ({n} LEDs) {times}x — watch the case");
            for i in 0..times {
                ctl.send_direct(&z, &lit).map_err(|e| e.to_string())?;
                std::thread::sleep(Duration::from_millis(700));
                ctl.send_direct(&z, &dark).map_err(|e| e.to_string())?;
                std::thread::sleep(Duration::from_millis(500));
                println!("  blink {}/{}", i + 1, times);
            }
        }
        Cmd::Demo { name, color, zone, secs, leds, fps } => {
            let zi = resolve_zone(&ctl, zone)?;
            let z = ctl.zones[zi].clone();
            let anim = Animation::parse(&name, color)
                .ok_or_else(|| format!("unknown animation '{name}' (try `aura-rs effects`)"))?;
            let n = resolve_leds(&ctl, zi, leds);
            unsafe { ffi::timeBeginPeriod(1) };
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
            }
        }
    }
    Ok(())
}




// ---------------------------------------------------------------------------
// Daemon: own the controller forever, survive sleep/resume and device resets
// ---------------------------------------------------------------------------

/// Print to the console AND append to `%LOCALAPPDATA%\aura-rs\daemon.log`.
///
/// The daemon runs with no window at logon, so the file is the only way to tell
/// afterwards whether it started, found the controller, or died.
fn say(msg: &str) {
    // stdout can be gone: GUI and daemon modes free the console, and a failed
    // print must not take the streaming loop down with it.
    {
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), "{msg}");
    }
    // Under the boot task this runs as SYSTEM, whose LOCALAPPDATA is the system
    // profile. Follow the explicit config path instead so the log lands next to
    // the file the user actually edits.
    let dir = std::env::var_os("AURA_CONFIG")
        .map(std::path::PathBuf::from)
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|d| {
            let mut p = std::path::PathBuf::from(d);
            p.push("aura-rs");
            p
        }));
    if let Some(dir) = dir {
        let _ = std::fs::create_dir_all(&dir);
        let mut p = dir;
        p.push("daemon.log");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            use std::io::Write;
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let _ = writeln!(f, "[{secs}] {msg}");
        }
    }
}

use std::sync::atomic::{AtomicBool, Ordering};

/// Gate for the in-process stream thread: false while the window is drawing.
static STREAM_ENABLED: AtomicBool = AtomicBool::new(false);
/// True once that thread has been spawned.
static STREAM_THREAD: AtomicBool = AtomicBool::new(false);
/// True while this process holds the controller and writes to it.
static DEVICE_OK: AtomicBool = AtomicBool::new(false);
/// True only for the thread embedded in the GUI. A standalone daemon ignores the
/// gate below — it has no window to compete with, and gating it left the board
/// dark until the desktop app started.
static IS_EMBEDDED: AtomicBool = AtomicBool::new(false);

pub fn has_device() -> bool {
    DEVICE_OK.load(Ordering::Relaxed)
}

/// Firmware string of the controller this process opened.
///
/// The GUI never opens the device — the background thread is the only writer —
/// so without somewhere shared to put it the About card would show a dash for
/// the whole session.
static FIRMWARE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn firmware() -> String {
    FIRMWARE
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .unwrap_or_default()
}

/// Start the background streamer. It opens the controller immediately and then
/// idles until enabled, so taking over costs one frame instead of a device open.
pub fn start_stream() {
    let fps = load_defaults().fps.unwrap_or(60);
    IS_EMBEDDED.store(true, Ordering::SeqCst);
    if STREAM_THREAD.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let _ = run_daemon(fps);
        STREAM_THREAD.store(false, Ordering::SeqCst);
    });
}

pub fn set_stream_enabled(on: bool) {
    STREAM_ENABLED.store(on, Ordering::SeqCst);
}
fn run_daemon(fps: u64) -> Result<(), String> {
    say(&format!("daemon starting (fps={fps})"));
    unsafe { ffi::timeBeginPeriod(1) };
    let frame_time = Duration::from_micros(1_000_000 / fps.max(1));
    let start = Instant::now();
    let mut next_frame = Instant::now();

    let mut ctl: Option<AuraController> = None;
    let mut zone_idx = 2usize;
    let mut leds = 8usize;
    let mut band_map: Vec<usize> = Vec::new();
    let mut anim_name = String::new();
    let mut anim = Animation::Off;
    let mut fw_effect: Option<Effect> = None;
    let mut fw_applied = false;
    let mut color = Rgb::new(255, 255, 255);
    let mut color2 = Rgb::new(0, 0, 0);
    let mut music_mode: Option<usize> = None;
    let mut smooth = crate::music::Smoother::default();
    let mut react = crate::music::React::default();
    // The window renders through render(), which scales time by speed and
    // applies saturation/brightness. Rendering raw here would make the two
    // writers disagree on phase.
    let mut mods = crate::fx::Mods::default();
    // Start already overdue: the first pass must load the configuration, or the
    // strip spends the first two seconds painting black frames.
    let mut last_sent = Instant::now();
    let mut reload_at = Instant::now() - Duration::from_secs(5);
    let mut waiting_logged = false;

    loop {
        // Pick up configuration changes without a restart.
        // The embedded thread is the only writer in a session, so a two-second
        // poll meant every effect change took seconds to appear. Reading a small
        // text file five times a second costs nothing.
        let poll = if IS_EMBEDDED.load(Ordering::SeqCst) {
            Duration::from_millis(200)
        } else {
            Duration::from_secs(2)
        };
        if reload_at.elapsed() >= poll {
            reload_at = Instant::now();
            let d = load_defaults();
            if let Some(z) = d.zone {
                zone_idx = z;
            }
            // Per-zone count first: an ARGB header carries whatever the user
            // wired to it, and the four zones need not agree.
            if let Some(l) = d.zone_leds()[zone_idx.min(crate::config::ZONES - 1)].or(d.leds) {
                leds = l.max(1);
            }
            // Per-LED frequency binding. An absent or short list leaves the
            // rest on the even spread, so a stale map cannot black a strip.
            if let Some(s) = d.band_map.as_deref() {
                band_map = s
                    .split(',')
                    .filter_map(|t| t.trim().parse::<usize>().ok())
                    .take(crate::audio::BANDS)
                    .collect();
                band_map.truncate(leds);
            }
            if let Some(c) = d.color.as_deref().and_then(Rgb::parse) {
                color = c;
            }
            if let Some(c) = d.color2.as_deref().and_then(Rgb::parse) {
                color2 = c;
            }
            // The music settings live in the same `spectrum` key the GUI writes:
            // mode,kick,levelSmooth,kickSmooth,ratio,floor. Without this the
            // background thread played a degraded effect (no hits, default
            // smoothing) while the window was hidden.
            if let Some(spec) = d.spectrum.as_deref() {
                let f: Vec<&str> = spec.split(',').collect();
                if f.len() >= 4 {
                    react.kick = f[1].trim() == "1";
                    if let Ok(v) = f[2].trim().parse::<u32>() {
                        react.level_smooth = (v.min(100) as f32) / 100.0;
                    }
                    if let Ok(v) = f[3].trim().parse::<u32>() {
                        react.kick_smooth = (v.min(100) as f32) / 100.0;
                    }
                }
                if f.len() >= 6 {
                    let ratio = f[4].trim().parse::<u32>().unwrap_or(50).min(100) as f32 / 100.0;
                    let floor = f[5].trim().parse::<u32>().unwrap_or(50).min(100) as f32 / 100.0;
                    crate::audio::set_sensitivity(ratio, floor);
                }
                // Seventh field is the onset detector; older configs stop at
                // six, which leaves SuperFlux selected.
                if let Some(v) = f.get(6).and_then(|v| v.trim().parse::<u32>().ok()) {
                    crate::audio::set_detector(v.min(2) as u8);
                }
            }
            if let Some(v) = d.saturation {
                mods.saturation = v;
            }
            if let Some(v) = d.brightness {
                mods.brightness = v;
            }
            if let Some(v) = d.speed {
                mods.speed = v.max(0.05);
            }
            let wanted = d.anim.unwrap_or_else(|| "off".into());
            if wanted != anim_name {
                anim_name = wanted.clone();
                fw_applied = false;
                if let Some(rest) = anim_name.strip_prefix("music:") {
                    // Music frames come from the loopback analyser, not from the
                    // animation engine; the capture only runs while one is picked.
                    music_mode = crate::music::index_of(rest);
                    crate::audio::start();
                    fw_effect = None;
                    anim = Animation::Off;
                } else if let Some(rest) = anim_name.strip_prefix("fw:") {
                    music_mode = None;
                    crate::audio::stop();
                    fw_effect = Effect::from_name(rest);
                    anim = Animation::Off;
                } else {
                    music_mode = None;
                    crate::audio::stop();
                    fw_effect = None;
                    anim = Animation::parse(&anim_name, color).unwrap_or(Animation::Off);
                }
                say(&format!("effect -> {anim_name}"));
            } else if fw_effect.is_none() {
                // Colour may have changed for the same animation.
                anim = Animation::parse(&anim_name, color).unwrap_or(Animation::Off);
            }
        }

        if ctl.is_none() {
            match find_controller(None) {
                Ok(c) => {
                    say(&format!("controller connected ({} zones)", c.zones.len()));
                    DEVICE_OK.store(true, Ordering::Relaxed);
                    if let Ok(mut g) = FIRMWARE.lock() {
                        *g = Some(c.firmware.clone());
                    }
                    ctl = Some(c);
                }
                Err(e) => {
                    if !waiting_logged { say(&format!("waiting for controller: {e}")); waiting_logged = true; }
                    fw_applied = false;
                    // Retry briskly at first: when the GUI hands the strip over it
                    // has only just released the handle, and a 2 s back-off there
                    // left the lights dark for several seconds.
                    let wait = if start.elapsed() < Duration::from_secs(6) {
                        Duration::from_millis(120)
                    } else {
                        Duration::from_secs(2)
                    };
                    std::thread::sleep(wait);
                    continue;
                }
            }
        }

        let Some(zone) = ctl.as_ref().and_then(|c| c.zones.get(zone_idx).cloned()) else {
            ctl = None;
            continue;
        };

        if let Some(effect) = fw_effect {
            if !fw_applied {
                let ctl_ref = ctl.as_ref().expect("controller present");
                if let Some(z) = ctl_ref.zones.get(zone_idx).cloned() {
                    let _ = ctl_ref.send_effect(&z, effect, color, leds);
                    say(&format!("firmware effect applied on zone {zone_idx}"));
                }
                fw_applied = true;
            }
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }

        // A boot daemon runs in session 0, which has no render endpoint of its own,
        // so it cannot capture anything. It yields rather than painting black over
        // a working strip. The embedded thread runs in the user session and can
        // capture, so yielding there just froze the strip until something played.
        if !IS_EMBEDDED.load(Ordering::SeqCst)
            && music_mode.is_some()
            && !crate::audio::current().live
        {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }

        // Another process can write the same device, but only one of us should.
        // The GUI keeps the strip while it is drawing; this thread takes over the
        // moment the window stops being repainted. The device stays open either
        // way, so taking over costs one frame instead of a device open.
        let snap = crate::audio::current();
        // Measured, not assumed: a fixed 1/fps makes the envelope run fast or slow
        // whenever a frame is late.
        let dt = last_sent.elapsed().as_secs_f32().clamp(0.001, 0.25);
        last_sent = Instant::now();
        smooth.update(&snap, dt, react);
        let frame = match music_mode {
            Some(m) => crate::music::render(
                m,
                start.elapsed().as_secs_f32(),
                &smooth,
                snap.live,
                &band_map,
                snap.beat,
                [color, color2],
                leds,
                react,
            ),
            None => anim.render(start.elapsed().as_secs_f32(), leds, mods),
        };
        // Only the embedded thread obeys the GUI's gate. A standalone daemon —
        // the SYSTEM task that lights the board before logon — must keep
        // writing, or the strip stays dark until the desktop app starts.
        let embedded = IS_EMBEDDED.load(Ordering::SeqCst);
        // A standalone daemon stands down once a desktop session is driving the
        // strip; before logon nothing else can, so it keeps writing.
        let session_owns = !embedded && crate::ffi::session_driver_present();
        if (embedded && !STREAM_ENABLED.load(Ordering::SeqCst)) || session_owns {
            std::thread::sleep(Duration::from_millis(4));
            continue;
        }

        let result = ctl
            .as_ref()
            .expect("controller present")
            .send_direct(&zone, &frame);

        if let Err(e) = result {
            // Sleep/resume or the vendor service reclaiming the device lands here.
            say(&format!("write failed ({e}); reconnecting"));
            ctl = None;
            std::thread::sleep(Duration::from_millis(500));
            continue;
        }

        next_frame += frame_time;
        let now = Instant::now();
        if next_frame > now {
            std::thread::sleep(next_frame - now);
        } else {
            next_frame = now;
        }
    }
}




