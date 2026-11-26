//! The mainboard controller model: discovery, zone layout and command emission.

use crate::ffi::Sleep;
use crate::hid::HidDevice;
use crate::proto::*;
use std::cell::RefCell;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneKind {
    /// LEDs soldered onto the board (and the 12V headers wired with them).
    Fixed,
    /// Addressable / ARGB header driven as a strip.
    Addressable,
}

#[derive(Debug, Clone)]
pub struct Zone {
    pub index: usize,
    pub name: String,
    pub kind: ZoneKind,
    /// Channel byte used by the effect commands (`0x35` / `0x36`).
    pub effect_channel: u8,
    /// Command byte used by the direct mode (`0x40`).
    pub direct_channel: u8,
    /// LED count the firmware reports for this zone.
    pub leds: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb { r, g, b }
    }

    pub fn parse(s: &str) -> Option<Rgb> {
        let s = s.trim().trim_start_matches('#');
        let v = u32::from_str_radix(s, 16).ok()?;
        match s.len() {
            6 => Some(Rgb::new((v >> 16) as u8, (v >> 8) as u8, v as u8)),
            3 => {
                let r = ((v >> 8) & 0xF) as u8;
                let g = ((v >> 4) & 0xF) as u8;
                let b = (v & 0xF) as u8;
                Some(Rgb::new(r * 17, g * 17, b * 17))
            }
            _ => None,
        }
    }

    pub fn to_hsv(self) -> (f32, f32, f32) {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let h = if d == 0.0 {
            0.0
        } else if max == r {
            60.0 * (((g - b) / d) % 6.0)
        } else if max == g {
            60.0 * (((b - r) / d) + 2.0)
        } else {
            60.0 * (((r - g) / d) + 4.0)
        };
        let h = if h < 0.0 { h + 360.0 } else { h };
        let s = if max == 0.0 { 0.0 } else { d / max };
        (h, s, max)
    }

    pub fn from_hsv(h: f32, s: f32, v: f32) -> Rgb {
        let h = h.rem_euclid(360.0);
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;
        let (r, g, b) = match (h / 60.0) as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        Rgb::new(
            ((r + m) * 255.0).round() as u8,
            ((g + m) * 255.0).round() as u8,
            ((b + m) * 255.0).round() as u8,
        )
    }

    /// Scale brightness by a 0.0–1.0 factor.
    pub fn scale(self, f: f32) -> Rgb {
        let f = f.clamp(0.0, 1.0);
        Rgb::new(
            (self.r as f32 * f) as u8,
            (self.g as f32 * f) as u8,
            (self.b as f32 * f) as u8,
        )
    }
}

pub struct AuraController {
    dev: HidDevice,
    pub firmware: String,
    pub config: ConfigTable,
    pub zones: Vec<Zone>,
    /// Effect channels already switched into direct mode. Re-sending the mode
    /// switch on every frame resets the channel and shows up as flicker.
    direct: RefCell<HashSet<u8>>,
}

impl AuraController {
    /// Open the controller and read its capability table.
    pub fn open(dev: HidDevice) -> Result<Self, String> {
        let mut ctl = AuraController {
            dev,
            firmware: String::new(),
            config: ConfigTable::default(),
            zones: Vec::new(),
            direct: RefCell::new(HashSet::new()),
        };
        ctl.firmware = ctl.read_firmware().unwrap_or_default();
        match ctl.read_config() {
            Some(cfg) => ctl.config = cfg,
            None => return Err("controller did not answer the config-table request".into()),
        }
        ctl.build_zones();
        ctl.set_gen1();
        Ok(ctl)
    }

    fn read_reply(&self) -> Vec<u8> {
        let mut buf = vec![0u8; 65.max(self.dev.input_report_len as usize)];
        let mut out = Vec::new();
        // The controller answers on the interrupt endpoint; a couple of short
        // sleeps cover the firmware's response latency.
        for _ in 0..8 {
            match self.dev.read(&mut buf) {
                Ok(n) if n > 0 => {
                    out.extend_from_slice(&buf[..n]);
                    if n >= 2 {
                        break;
                    }
                }
                _ => unsafe { Sleep(20) },
            }
        }
        out
    }

    pub fn read_firmware(&self) -> Option<String> {
        let r = Report::new().cmd(REQ_FIRMWARE);
        self.send(&r).ok()?;
        let reply = self.read_reply();
        parse_firmware(&reply)
    }

    fn read_config(&self) -> Option<ConfigTable> {
        let r = Report::new().cmd(REQ_CONFIG_TABLE);
        self.send(&r).ok()?;
        let reply = self.read_reply();
        ConfigTable::from_reply(&reply)
    }

    /// Put the controller into "generation 1" mode — the vendor HAL does this
    /// once at init, before any colour is sent.
    pub fn set_gen1(&self) {
        let r = Report::new().cmd(0x52).byte(2, 0x53).byte(3, 0x00).byte(4, 0x01);
        let _ = self.send(&r);
    }

    fn build_zones(&mut self) {
        let mut zones = Vec::new();
        let leds = self.config.mainboard_leds();
        let argb = self.config.argb_headers();
        // AULA3-AR32 based controllers number ARGB effect channels from zero.
        let argb_from_zero = self.firmware.starts_with("AULA3-AR32");
        let mut effect_channel: u8 = 0;

        if leds > 0 {
            let ch = if argb_from_zero { argb } else { 0 };
            zones.push(Zone {
                index: 0,
                name: format!("Mainboard ({} LEDs, {} RGB headers)", leds, self.config.rgb_headers()),
                kind: ZoneKind::Fixed,
                effect_channel: ch,
                direct_channel: 0x04,
                leds,
            });
            if !argb_from_zero {
                effect_channel = 1;
            }
        }

        for i in 0..argb {
            zones.push(Zone {
                index: zones.len(),
                name: format!("Addressable header {}", i + 1),
                kind: ZoneKind::Addressable,
                effect_channel: effect_channel + i,
                direct_channel: i,
                // A strip length the user can override on the command line.
                leds: 1,
            });
        }
        self.zones = zones;
    }

    /// Write one report, optionally tracing the exact bytes (`AURA_TRACE=1`).
    fn send(&self, r: &Report) -> std::io::Result<()> {
        if std::env::var_os("AURA_TRACE").is_some() {
            let hex: Vec<String> = r.bytes().iter().map(|b| format!("{:02X}", b)).collect();
            eprintln!("TX {}", hex.join(" "));
        }
        self.dev.write(r.bytes()).map(|_| ())
    }

    /// Switch a channel into firmware "direct" mode.
    ///
    /// The controller keeps running whatever effect was last selected and
    /// silently ignores `0x40` colour packets until the channel is in direct
    /// mode — the vendor HAL does this through the same `0x35` effect command
    /// with mode `0xFF`.
    ///
    /// Switching is idempotent: re-sending it while streaming resets the
    /// channel, which is visible as flicker, so it is only sent when the
    /// channel is not already in direct mode.
    pub fn enter_direct(&self, zone: &Zone) -> std::io::Result<()> {
        if self.direct.borrow().contains(&zone.effect_channel) {
            return Ok(());
        }
        let r = Report::new()
            .cmd(CMD_EFFECT)
            .byte(2, zone.effect_channel)
            .byte(3, 0x00)
            .byte(4, 0x00)
            .byte(5, Effect::Direct as u8);
        self.send(&r)?;
        self.direct.borrow_mut().insert(zone.effect_channel);
        Ok(())
    }

    /// Push per-LED colours in direct mode. Chunked at 20 LEDs per report.
    pub fn send_direct(&self, zone: &Zone, colors: &[Rgb]) -> std::io::Result<()> {
        let total = colors.len();
        if total == 0 {
            return Ok(());
        }
        self.enter_direct(zone)?;
        let mut command = zone.direct_channel;
        let mut leds_offset: u8 = 0;
        let mut configured = 0usize;

        while configured < total {
            let mut in_packet = LEDS_PER_PACKET;
            if configured + in_packet >= total {
                in_packet = total - configured;
                command |= DIRECT_FLAG_APPLY;
            }

            let mut r = Report::new()
                .cmd(CMD_DIRECT)
                .byte(2, command)
                .byte(3, leds_offset)
                .byte(4, in_packet as u8);

            for i in 0..in_packet {
                let c = colors[configured + i];
                r = r
                    .byte(5 + i * 3, c.r)
                    .byte(5 + i * 3 + 1, c.g)
                    .byte(5 + i * 3 + 2, c.b);
            }
            self.send(&r)?;

            configured += in_packet;
            leds_offset = leds_offset.wrapping_add(in_packet as u8);
            if configured > 255 {
                command |= DIRECT_FLAG_OVERFLOW;
                leds_offset = (configured - 256) as u8;
            }
        }
        Ok(())
    }

    /// Configure a firmware-side effect.
    pub fn send_effect(
        &self,
        zone: &Zone,
        effect: Effect,
        color: Rgb,
        leds: usize,
    ) -> std::io::Result<()> {
        if effect == Effect::Direct {
            return self.enter_direct(zone);
        }
        // Selecting an effect takes the channel out of direct mode.
        self.direct.borrow_mut().remove(&zone.effect_channel);
        // 0x35: effect selection
        let r = Report::new()
            .cmd(CMD_EFFECT)
            .byte(2, zone.effect_channel)
            .byte(3, 0x00)
            .byte(4, 0x00)
            .byte(5, effect as u8);
        self.send(&r)?;

        // 0x36: colour + channel mask for the selected effect
        // The firmware treats each addressable header as a single logical
        // LED, so the mask stays 1. Widening it to the strip length (a tempting
        // fix for the silent effects) stops the solid effects from working at
        // all, so it must not follow `leds`.
        let _ = leds;
        let mask: u16 = 0x0001;
        let r = Report::new()
            .cmd(CMD_EFFECT_COLOR)
            .byte(2, (mask >> 8) as u8)
            .byte(3, (mask & 0xff) as u8)
            .byte(4, 0x00)
            .byte(5, color.r)
            .byte(6, color.g)
            .byte(7, color.b);
        self.send(&r)?;

        // Commit: this is the packet that actually changes what you see.
        let r = Report::new().cmd(CMD_COMMIT).byte(2, 0x55);
        self.send(&r)?;
        Ok(())
    }

    pub fn commit(&self) -> std::io::Result<()> {
        let r = Report::new().cmd(CMD_COMMIT).byte(2, 0x55);
        self.send(&r)
    }

    pub fn device(&self) -> &HidDevice {
        &self.dev
    }
}



