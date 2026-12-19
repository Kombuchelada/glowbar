//! Checks the encoder against docs/protocol-vectors.txt, the reports the Swift encoder builds.
//! The Swift tests check the same file, so the two implementations can't drift apart.

use glowbar::protocol::{self, ControllerInfo, Effect, LightingSettings, REPORT_LENGTH, Report, Rgb};

const VECTORS: &str = include_str!("../../docs/protocol-vectors.txt");

fn report_from_hex(hex: &str) -> Report {
    assert_eq!(hex.len(), REPORT_LENGTH * 2, "a report is {REPORT_LENGTH} bytes: {hex}");
    std::array::from_fn(|index| u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).expect("hex digits"))
}

fn hex(report: &Report) -> String {
    report.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn builds_the_same_reports_as_the_shared_vectors() {
    let mut effects_seen = Vec::new();
    for line in VECTORS.lines().filter(|line| !line.starts_with('#') && !line.is_empty()) {
        let fields: Vec<&str> = line.split(' ').collect();
        let built = match fields[..] {
            ["control", "queryInfo", _] => protocol::query_info_report(),
            ["control", "reset", _] => protocol::reset_report(),
            ["control", "apply", _] => protocol::apply_report(),
            ["control", "disableStripStreaming", _] => protocol::disable_strip_streaming_report(),
            ["effect", name, speed, brightness, color, _] => {
                let effect = Effect::from_id(name).unwrap_or_else(|| panic!("no effect named {name}"));
                effects_seen.push(effect);
                protocol::effect_report(&LightingSettings {
                    effect,
                    color: Rgb::from_hex(color).expect("a color"),
                    speed: speed.parse().expect("a speed"),
                    brightness: brightness.parse().expect("a brightness"),
                })
            }
            _ => panic!("a vector line this test doesn't understand: {line}"),
        };
        let expected = report_from_hex(fields[fields.len() - 1]);
        assert_eq!(hex(&built), hex(&expected), "{}", fields[..fields.len() - 1].join(" "));
    }
    for effect in Effect::ALL {
        assert!(effects_seen.contains(&effect), "the vectors have no report for {}", effect.id());
    }
}

#[test]
fn parses_the_info_reply_and_detects_fo_firmware() {
    let mut reply = [0u8; 64];
    reply[0] = 0xCC;
    reply[1] = 3;
    reply[2] = 7;
    reply[4..8].copy_from_slice(&[0x02, 0x00, 0x04, 0x01]);
    reply[12..17].copy_from_slice(b"FO32U");
    reply[56..60].copy_from_slice(&[0x95, 0x82, 0x00, 0x00]);

    let info = ControllerInfo::parse(&reply).expect("a full reply");
    assert_eq!((info.product, info.device_number), (3, 7));
    assert_eq!(info.product_string, "FO32U");
    assert_eq!(info.firmware_version(), "1.4.0.2");
    assert_eq!(info.chip_id, 0x8295);
    assert!(info.is_fo_series());

    // Firmware 1.3.0.2 is neither generation the FO-series check accepts.
    reply[4..8].copy_from_slice(&[0x02, 0x00, 0x03, 0x01]);
    assert!(!ControllerInfo::parse(&reply).expect("a full reply").is_fo_series());
    // The other accepted generation: lowest byte 1.
    reply[4..8].copy_from_slice(&[0x01, 0x00, 0x03, 0x01]);
    assert!(ControllerInfo::parse(&reply).expect("a full reply").is_fo_series());

    assert_eq!(ControllerInfo::parse(&reply[..63]), None);
}
