//! The ASUS Aura USB report protocol.
//!
//! Every message is one 65-byte HID output report whose first byte is the
//! report ID `0xEC`. Command bytes were recovered from `Aac3572MbHal_x86.exe`
//! (the mainboard HAL shipped by ASUS) and cross-checked against the frame the
//! vendor service emits for a commit (`EC 3F 55`).

pub const REPORT_ID: u8 = 0xEC;
pub const REPORT_LEN: usize = 65;

/// Payload available after the 5-byte command header.
pub const LEDS_PER_PACKET: usize = 0x14; // 20 LEDs * 3 bytes = 60 bytes

/// Request the firmware string. Reply ID: 0x02, string at bytes 2..18.
pub const REQ_FIRMWARE: u8 = 0x82;
/// Request the configuration table. Reply ID: 0x30, 60 bytes at offset 4.
pub const REQ_CONFIG_TABLE: u8 = 0xB0;

/// Direct (per-LED) colour control.
pub const CMD_DIRECT: u8 = 0x40;
/// Effect selection.
pub const CMD_EFFECT: u8 = 0x35;
/// Colour carried alongside an effect.
pub const CMD_EFFECT_COLOR: u8 = 0x36;
/// Commit the staged frame — this is what actually changes the LEDs.
pub const CMD_COMMIT: u8 = 0x3F;

/// Flags OR-ed into the direct-mode command byte.
pub const DIRECT_FLAG_APPLY: u8 = 0x80;
pub const DIRECT_FLAG_OVERFLOW: u8 = 0x10;

/// Reply identifiers the controller answers with.
pub const REPLY_FIRMWARE: u8 = 0x02;
pub const REPLY_CONFIG_TABLE: u8 = 0x30;

/// A single 65-byte report under construction.
pub struct Report {
    pub buf: [u8; REPORT_LEN],
}

impl Report {
    pub fn new() -> Self {
        let mut buf = [0u8; REPORT_LEN];
        buf[0] = REPORT_ID;
        Report { buf }
    }

    pub fn cmd(mut self, cmd: u8) -> Self {
        self.buf[1] = cmd;
        self
    }

    pub fn byte(mut self, index: usize, value: u8) -> Self {
        if index < REPORT_LEN {
            self.buf[index] = value;
        }
        self
    }

    pub fn bytes(&self) -> &[u8] {
        &self.buf
    }
}

impl Default for Report {
    fn default() -> Self {
        Self::new()
    }
}

/// Capabilities the controller reports about itself.
#[derive(Debug, Clone)]
pub struct ConfigTable {
    pub raw: [u8; 60],
}

impl Default for ConfigTable {
    fn default() -> Self {
        ConfigTable { raw: [0u8; 60] }
    }
}

impl ConfigTable {
    pub fn from_reply(reply: &[u8]) -> Option<Self> {
        if reply.len() < 64 || reply[1] != REPLY_CONFIG_TABLE {
            return None;
        }
        let mut raw = [0u8; 60];
        raw.copy_from_slice(&reply[4..64]);
        Some(ConfigTable { raw })
    }

    /// Number of addressable (ARGB) headers.
    pub fn argb_headers(&self) -> u8 {
        self.raw[0x02]
    }

    /// Number of LEDs soldered on the board itself.
    pub fn mainboard_leds(&self) -> u8 {
        self.raw[0x1B]
    }

    /// Number of 12V RGB headers.
    pub fn rgb_headers(&self) -> u8 {
        self.raw[0x1D]
    }

    /// A compact human readable dump, six bytes per line like the vendor log.
    pub fn dump(&self) -> String {
        let mut s = String::new();
        for (i, chunk) in self.raw.chunks(6).enumerate() {
            let g = |n: usize| chunk.get(n).copied().unwrap_or(0);
            s.push_str(&format!(
                "  {:02X}: {:02X} {:02X} {:02X} {:02X} {:02X} {:02X}\n",
                i * 6,
                g(0),
                g(1),
                g(2),
                g(3),
                g(4),
                g(5)
            ));
        }
        s
    }
}

/// The firmware string, e.g. `AULA3-AR32-0101`.
pub fn parse_firmware(reply: &[u8]) -> Option<String> {
    if reply.len() < 18 || reply[1] != REPLY_FIRMWARE {
        return None;
    }
    let end = reply[2..18].iter().position(|&c| c == 0).unwrap_or(16);
    Some(String::from_utf8_lossy(&reply[2..2 + end]).to_string())
}

/// Effect identifiers understood by the controller firmware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Effect {
    Off = 0x00,
    Static = 0x01,
    Breathing = 0x02,
    Flashing = 0x03,
    SpectrumCycle = 0x04,
    Rainbow = 0x05,
    SpectrumCycleBreathing = 0x06,
    ChaseFade = 0x07,
    SpectrumCycleChaseFade = 0x08,
    Chase = 0x09,
    SpectrumCycleChase = 0x0A,
    SpectrumCycleWave = 0x0B,
    ChaseRainbowPulse = 0x0C,
    RandomFlicker = 0x0D,
    Music = 0x0E,
    GentleTransition = 0x10,
    WavePropagation = 0x11,
    WavePropagationPause = 0x12,
    RedPulse = 0x13,
    Direct = 0xFF,
}

impl Effect {
    pub fn from_name(name: &str) -> Option<Effect> {
        let n = name.to_ascii_lowercase().replace(['-', '_', ' '], "");
        Some(match n.as_str() {
            "off" => Effect::Off,
            "static" => Effect::Static,
            "breathing" | "breath" => Effect::Breathing,
            "flashing" | "flash" => Effect::Flashing,
            "spectrumcycle" | "colorcycle" => Effect::SpectrumCycle,
            "rainbow" => Effect::Rainbow,
            "rainbowbreathing" | "breathrainbow" => Effect::SpectrumCycleBreathing,
            "chasefade" => Effect::ChaseFade,
            "spectrumcyclechasefade" => Effect::SpectrumCycleChaseFade,
            "chase" => Effect::Chase,
            "spectrumcyclechase" => Effect::SpectrumCycleChase,
            "wave" | "spectrumcyclewave" => Effect::SpectrumCycleWave,
            "rainbowpulse" | "chaserainbowpulse" => Effect::ChaseRainbowPulse,
            "randomflicker" | "flicker" => Effect::RandomFlicker,
            "music" => Effect::Music,
            "gentletransition" => Effect::GentleTransition,
            "wavepropagation" => Effect::WavePropagation,
            "wavepropagationpause" => Effect::WavePropagationPause,
            "redpulse" => Effect::RedPulse,
            "direct" => Effect::Direct,
            _ => return None,
        })
    }

    pub fn all() -> &'static [(&'static str, Effect)] {
        &[
            ("off", Effect::Off),
            ("static", Effect::Static),
            ("breathing", Effect::Breathing),
            ("spectrum-cycle", Effect::SpectrumCycle),
            ("rainbow", Effect::Rainbow),
            ("rainbow-breathing", Effect::SpectrumCycleBreathing),
            ("wave", Effect::SpectrumCycleWave),
            ("random-flicker", Effect::RandomFlicker),
        ]
    }
}