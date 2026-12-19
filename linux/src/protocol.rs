//! The feature reports the lighting controller accepts, and the info reply it sends back.
//! Pure code with no I/O; see docs/PROTOCOL.md.
//!
//! This is a port of `Sources/GlowbarKit/LightingProtocol.swift`. Both encoders are checked
//! against docs/protocol-vectors.txt, so a byte changed in one fails the other's tests.

/// USB vendor ID of the lighting controller (ITE Tech).
pub const VENDOR_ID: u16 = 0x048D;
/// USB product ID of the lighting controller.
pub const PRODUCT_ID: u16 = 0x8295;
/// HID usage page of the lighting interface (vendor-defined).
pub const USAGE_PAGE: u16 = 0xFF89;
/// Report ID in byte 0 of every report.
pub const REPORT_ID: u8 = 0xCC;
/// Length of every report, report ID included.
pub const REPORT_LENGTH: usize = 64;

/// One feature report, report ID included.
pub type Report = [u8; REPORT_LENGTH];

// Command bytes (report[1]).
const CMD_EFFECT_ZONE_0: u8 = 0x20;
const CMD_EFFECT_ZONE_1: u8 = 0x21;
const CMD_APPLY: u8 = 0x28;
const CMD_STRIP_CONTROL: u8 = 0x32;
const CMD_QUERY_INFO: u8 = 0x60;

/// Lighting effects built into FO-series monitor firmware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    StaticColor,
    Pulse,
    Flash,
    DoubleFlash,
    ColorCycle,
    Scanner,
    Expand,
    RainbowWave,
    StarSlide,
    Meteor,
    Shaking,
    Recover,
    DoubleMeteor,
    ColorStack,
    ColorRain,
    Off,
}

impl Effect {
    pub const ALL: [Effect; 16] = [
        Effect::StaticColor,
        Effect::Pulse,
        Effect::Flash,
        Effect::DoubleFlash,
        Effect::ColorCycle,
        Effect::Scanner,
        Effect::Expand,
        Effect::RainbowWave,
        Effect::StarSlide,
        Effect::Meteor,
        Effect::Shaking,
        Effect::Recover,
        Effect::DoubleMeteor,
        Effect::ColorStack,
        Effect::ColorRain,
        Effect::Off,
    ];

    /// The name used on the command line and in saved settings; the same on every platform.
    pub fn id(self) -> &'static str {
        match self {
            Effect::StaticColor => "staticColor",
            Effect::Pulse => "pulse",
            Effect::Flash => "flash",
            Effect::DoubleFlash => "doubleFlash",
            Effect::ColorCycle => "colorCycle",
            Effect::Scanner => "scanner",
            Effect::Expand => "expand",
            Effect::RainbowWave => "rainbowWave",
            Effect::StarSlide => "starSlide",
            Effect::Meteor => "meteor",
            Effect::Shaking => "shaking",
            Effect::Recover => "recover",
            Effect::DoubleMeteor => "doubleMeteor",
            Effect::ColorStack => "colorStack",
            Effect::ColorRain => "colorRain",
            Effect::Off => "off",
        }
    }

    pub fn from_id(id: &str) -> Option<Effect> {
        Effect::ALL.into_iter().find(|effect| effect.id() == id)
    }

    /// Whether the firmware uses the chosen color for this effect.
    pub fn uses_color(self) -> bool {
        use Effect::*;
        matches!(self, StaticColor | Pulse | Flash | DoubleFlash | StarSlide | Meteor | Shaking | DoubleMeteor)
    }

    /// Whether the firmware uses the chosen speed for this effect.
    pub fn uses_speed(self) -> bool {
        use Effect::*;
        !matches!(self, StaticColor | Scanner | Expand | RainbowWave | Off)
    }

    /// Whether the firmware uses the chosen brightness for this effect.
    pub fn uses_brightness(self) -> bool {
        use Effect::*;
        !matches!(self, Pulse | Scanner | Expand | RainbowWave | Off)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Effect::StaticColor => "Static",
            Effect::Pulse => "Pulse",
            Effect::Flash => "Flash",
            Effect::DoubleFlash => "Double Flash",
            Effect::ColorCycle => "Color Cycle",
            Effect::Scanner => "Scanner",
            Effect::Expand => "Expand",
            Effect::RainbowWave => "Wave",
            Effect::StarSlide => "Star Slide",
            Effect::Meteor => "Meteor",
            Effect::Shaking => "Shaking",
            Effect::Recover => "Recover",
            Effect::DoubleMeteor => "Double Meteor",
            Effect::ColorStack => "Color Stack",
            Effect::ColorRain => "Color Rain",
            Effect::Off => "Off",
        }
    }
}

/// 24-bit RGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Rgb {
    /// Default accent color (0xFF4200).
    pub const ORANGE: Rgb = Rgb { red: 0xFF, green: 0x42, blue: 0x00 };

    /// Parses `RRGGBB`, with or without a leading `#`.
    pub fn from_hex(hex: &str) -> Option<Rgb> {
        let digits = hex.strip_prefix('#').unwrap_or(hex);
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(digits, 16).ok()?;
        Some(Rgb { red: (value >> 16) as u8, green: (value >> 8) as u8, blue: value as u8 })
    }

    fn packed(self) -> u32 {
        u32::from(self.red) << 16 | u32::from(self.green) << 8 | u32::from(self.blue)
    }
}

/// What the light bar should show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightingSettings {
    pub effect: Effect,
    pub color: Rgb,
    /// 1 (slowest) to 6 (fastest); values outside are clamped.
    pub speed: u8,
    /// 1 (15 %) to 10 (100 %); values outside are clamped.
    pub brightness: u8,
}

impl LightingSettings {
    pub const SPEED_MIN: u8 = 1;
    pub const SPEED_MAX: u8 = 6;
    pub const BRIGHTNESS_MIN: u8 = 1;
    pub const BRIGHTNESS_MAX: u8 = 10;

    /// `effect` with the default color, speed 3 and full brightness.
    pub fn new(effect: Effect) -> LightingSettings {
        LightingSettings { effect, color: Rgb::ORANGE, speed: 3, brightness: 10 }
    }
}

/// Brightness levels 1..=10, in percent.
pub const BRIGHTNESS_PERCENT: [u8; 10] = [15, 20, 30, 40, 50, 60, 70, 80, 90, 100];

// Timings in ms for speed levels 1..=6 (slowest to fastest).
const BREATHING: [(u16, u16); 6] = [(1600, 1600), (1400, 1400), (1200, 1200), (1000, 1000), (900, 900), (800, 800)];
const FLASH_GAP: [u16; 6] = [2400, 2200, 2000, 1800, 1600, 1400];
const DOUBLE_FLASH_GAP: [u16; 6] = [2600, 2400, 2200, 2000, 1800, 1600];
const CYCLE: [(u16, u16); 6] = [(2500, 2400), (1200, 1100), (1100, 1000), (1000, 900), (900, 800), (800, 700)];

// Timings for the strip animations, speed levels 1..=6.
const STAR_SLIDE_TIMING: [u16; 6] = [240, 176, 150, 128, 101, 64];
const METEOR_TIMING: [(u16, u16); 6] = [(204, 704), (172, 544), (188, 380), (108, 348), (76, 256), (44, 128)];
const SHAKING_TIMING: [(u16, u16); 6] = [(160, 150), (120, 150), (80, 150), (60, 150), (40, 150), (20, 150)];
const RECOVER_TIMING: [(u16, u16); 6] = [(288, 150), (130, 150), (100, 150), (80, 150), (60, 150), (40, 150)];
const DOUBLE_METEOR_TIMING: [(u16, u16); 6] = [(192, 492), (160, 460), (128, 300), (96, 256), (64, 192), (48, 96)];
const COLOR_STACK_TIMING: [u16; 6] = [112, 96, 80, 64, 48, 32];
const COLOR_RAIN_TIMING: [u16; 6] = [160, 144, 128, 112, 96, 80];

/// The 32-byte effect parameter block, before it is laid out little-endian.
#[derive(Default)]
struct EffectData {
    zone_sel_0: u32,
    zone_sel_1: u32,
    mode: u8,
    max_brightness: u8,
    min_brightness: u8,
    color_0: u32,
    color_1: u32,
    time: [u16; 4],
    ctrl_0: u8,
    ctrl_1: u8,
    oem_0: u8,
    oem_1: u8,
}

impl EffectData {
    fn bytes(&self) -> [u8; 32] {
        let mut out = [0u8; 32];
        out[0..4].copy_from_slice(&self.zone_sel_0.to_le_bytes());
        out[4..8].copy_from_slice(&self.zone_sel_1.to_le_bytes());
        // out[8] is reserved.
        out[9] = self.mode;
        out[10] = self.max_brightness;
        out[11] = self.min_brightness;
        out[12..16].copy_from_slice(&self.color_0.to_le_bytes());
        out[16..20].copy_from_slice(&self.color_1.to_le_bytes());
        for (index, time) in self.time.iter().enumerate() {
            let at = 20 + index * 2;
            out[at..at + 2].copy_from_slice(&time.to_le_bytes());
        }
        out[28] = self.ctrl_0;
        out[29] = self.ctrl_1;
        out[30] = self.oem_0;
        out[31] = self.oem_1;
        out
    }
}

fn blank_report(command: u8) -> Report {
    let mut report = [0u8; REPORT_LENGTH];
    report[0] = REPORT_ID;
    report[1] = command;
    report
}

/// Asks for the info reply; read it with GetFeature afterwards.
pub fn query_info_report() -> Report {
    blank_report(CMD_QUERY_INFO)
}

/// Applies the latched effects (zone bit mask 3).
pub fn apply_report() -> Report {
    let mut report = blank_report(CMD_APPLY);
    report[2] = 3;
    report
}

/// Turns off host-streamed strip control; sent once per session.
pub fn disable_strip_streaming_report() -> Report {
    blank_report(CMD_STRIP_CONTROL)
}

/// Zero effect for zone 0; sent once per session to FO-series firmware.
pub fn reset_report() -> Report {
    let mut report = blank_report(CMD_EFFECT_ZONE_0);
    report[2] = 1;
    report
}

/// The effect report for FO-series monitors.
pub fn effect_report(settings: &LightingSettings) -> Report {
    let speed = settings.speed.clamp(LightingSettings::SPEED_MIN, LightingSettings::SPEED_MAX);
    let brightness = settings.brightness.clamp(LightingSettings::BRIGHTNESS_MIN, LightingSettings::BRIGHTNESS_MAX);
    let sp = usize::from(speed - 1);
    let level = BRIGHTNESS_PERCENT[usize::from(brightness - 1)];
    let mut d = EffectData::default();
    // The chosen color goes with every effect except Off and Scanner.
    let mut apply_color = true;

    match settings.effect {
        Effect::StaticColor => {
            d.mode = 1;
            d.max_brightness = level;
        }
        Effect::Pulse => {
            let (w0, w1) = BREATHING[sp];
            let n2 = w0 - w0 / 2;
            let n3 = w1 - w0 / 2;
            let n4 = n2 - 220;
            d.mode = 2;
            d.time = [n2, n3 - n4, n2 + n4 / 2, 0];
            d.max_brightness = 100;
            d.ctrl_1 = 1;
        }
        Effect::Flash => {
            d.mode = 3;
            d.time = [100, 100, FLASH_GAP[sp], 0];
            d.max_brightness = level;
            d.ctrl_1 = 1;
            d.oem_0 = 1;
        }
        Effect::DoubleFlash => {
            d.mode = 3;
            d.time = [100, 100, DOUBLE_FLASH_GAP[sp], 0];
            d.max_brightness = level;
            d.ctrl_1 = 1;
            d.oem_0 = 2;
        }
        Effect::ColorCycle => {
            let (t0, t1) = CYCLE[sp];
            d.mode = 4;
            d.time = [t0, t1, 0, 0];
            d.max_brightness = level;
            d.ctrl_0 = 7;
        }
        Effect::Scanner => {
            d.mode = 19;
            d.max_brightness = 100;
            d.color_0 = 0xFF_FFFF;
            d.time = [48, 0, 0, 0];
            apply_color = false;
        }
        Effect::Expand => {
            d.mode = 18;
            d.max_brightness = 100;
            d.time = [64, 0, 384, 300];
        }
        Effect::RainbowWave => {
            d.mode = 6;
            d.max_brightness = 100;
            d.color_1 = 0xF000;
            d.time = [123, 1600, 3200, 512];
            d.ctrl_0 = 7;
            d.ctrl_1 = 1;
        }
        Effect::StarSlide => {
            d.mode = 5;
            d.max_brightness = level;
            d.time = [STAR_SLIDE_TIMING[sp], 0, 0, 0];
            d.ctrl_1 = 1;
        }
        Effect::Meteor => {
            let (t0, t1) = METEOR_TIMING[sp];
            d.mode = 11;
            d.max_brightness = level;
            d.time = [t0, t1, 20, 512];
            d.ctrl_1 = 1;
        }
        Effect::Shaking => {
            let (t0, t1) = SHAKING_TIMING[sp];
            d.mode = 12;
            d.max_brightness = level;
            d.time = [t0, t1, 100, 100];
            d.ctrl_1 = 1;
            d.oem_0 = 1;
        }
        Effect::Recover => {
            let (t0, t1) = RECOVER_TIMING[sp];
            d.mode = 13;
            d.max_brightness = level;
            d.time = [t0, t1, 100, 100];
            d.ctrl_1 = 1;
            d.oem_0 = 1;
        }
        Effect::DoubleMeteor => {
            let (t0, t3) = DOUBLE_METEOR_TIMING[sp];
            d.mode = 14;
            d.max_brightness = level;
            d.time = [t0, 0, 0, t3];
            d.ctrl_1 = 1;
        }
        Effect::ColorStack => {
            d.mode = 15;
            d.max_brightness = level;
            d.time = [COLOR_STACK_TIMING[sp], 0, 0, 0];
            d.ctrl_1 = 1;
            d.oem_0 = 2;
        }
        Effect::ColorRain => {
            d.mode = 16;
            d.max_brightness = level;
            d.time = [COLOR_RAIN_TIMING[sp], 64, 0, 0];
            d.ctrl_0 = 7;
            d.ctrl_1 = 1;
            d.oem_0 = 1;
        }
        Effect::Off => {
            d.mode = 1;
            d.max_brightness = 100;
            apply_color = false;
        }
    }

    if apply_color {
        d.color_0 = settings.color.packed();
    }
    d.zone_sel_0 = 0xFFFF_FFFE;
    d.zone_sel_1 = 0x1FF;

    let mut report = blank_report(CMD_EFFECT_ZONE_1);
    report[2..34].copy_from_slice(&d.bytes());
    report
}

/// The controller's reply to the info query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerInfo {
    pub product: u8,
    pub device_number: u8,
    /// As sent, least significant byte first.
    pub firmware_bytes: [u8; 4],
    pub product_string: String,
    pub chip_id: u32,
}

impl ControllerInfo {
    /// Parses a GetFeature reply; `None` if it is shorter than a full report.
    pub fn parse(report: &[u8]) -> Option<ControllerInfo> {
        if report.len() < REPORT_LENGTH {
            return None;
        }
        let name = &report[12..40];
        let name = &name[..name.iter().position(|&b| b == 0).unwrap_or(name.len())];
        Some(ControllerInfo {
            product: report[1],
            device_number: report[2],
            firmware_bytes: [report[4], report[5], report[6], report[7]],
            product_string: String::from_utf8_lossy(name).into_owned(),
            chip_id: u32::from_le_bytes([report[56], report[57], report[58], report[59]]),
        })
    }

    /// Whether the firmware takes the FO-series command set.
    pub fn is_fo_series(&self) -> bool {
        self.firmware_bytes[2] == 4 || self.firmware_bytes[0] == 1
    }

    /// The firmware version, most significant part first.
    pub fn firmware_version(&self) -> String {
        let parts: Vec<String> = self.firmware_bytes.iter().rev().map(u8::to_string).collect();
        parts.join(".")
    }
}
