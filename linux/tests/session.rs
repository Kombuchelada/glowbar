//! The order of reports in a session (docs/PROTOCOL.md) and the firmware check that comes
//! before any command (docs/adr/0003-firmware-check-first.md), driven through a fake transport.

use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use glowbar::controller::{Controller, FeatureReports, LightingError};
use glowbar::protocol::{self, Effect, LightingSettings, Report};

/// What the controller under test sent, and what it gets back.
#[derive(Default)]
struct Wire {
    sent: Vec<Report>,
    info_reply: Vec<u8>,
    /// Fails the SetFeature at this position in `sent`, once.
    fail_at: Option<usize>,
}

#[derive(Clone, Default)]
struct FakeTransport(Rc<RefCell<Wire>>);

impl FeatureReports for FakeTransport {
    fn set_feature(&mut self, report: &Report) -> io::Result<()> {
        let mut wire = self.0.borrow_mut();
        if wire.fail_at == Some(wire.sent.len()) {
            wire.fail_at = None;
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }
        wire.sent.push(*report);
        Ok(())
    }

    fn get_feature(&mut self, _report_id: u8) -> io::Result<Vec<u8>> {
        Ok(self.0.borrow().info_reply.clone())
    }
}

fn info_reply(firmware: [u8; 4]) -> Vec<u8> {
    let mut reply = vec![0u8; 64];
    reply[0] = 0xCC;
    reply[4..8].copy_from_slice(&firmware);
    reply
}

const FO_FIRMWARE: [u8; 4] = [0x02, 0x00, 0x04, 0x01];

fn controller(reply: Vec<u8>) -> (FakeTransport, Controller<FakeTransport>) {
    let transport = FakeTransport::default();
    transport.0.borrow_mut().info_reply = reply;
    (transport.clone(), Controller::new(transport))
}

fn setup_reports() -> Vec<Report> {
    vec![protocol::query_info_report(), protocol::reset_report(), protocol::apply_report(), protocol::disable_strip_streaming_report()]
}

#[test]
fn first_effect_sets_the_session_up_and_later_effects_send_only_themselves() {
    let (wire, mut controller) = controller(info_reply(FO_FIRMWARE));
    let first = LightingSettings::new(Effect::Meteor);
    let second = LightingSettings::new(Effect::Off);

    controller.apply(&first).expect("first effect");
    let mut expected = setup_reports();
    expected.extend([protocol::effect_report(&first), protocol::apply_report()]);
    assert_eq!(wire.0.borrow().sent, expected);

    controller.apply(&second).expect("second effect");
    expected.extend([protocol::effect_report(&second), protocol::apply_report()]);
    assert_eq!(wire.0.borrow().sent, expected);
}

#[test]
fn firmware_that_is_not_fo_series_gets_the_info_query_and_nothing_else() {
    let (wire, mut controller) = controller(info_reply([0x02, 0x00, 0x03, 0x01]));

    let error = controller.apply(&LightingSettings::new(Effect::StaticColor)).expect_err("unsupported firmware");

    assert!(matches!(error, LightingError::UnsupportedFirmware(ref version) if version == "1.3.0.2"), "{error:?}");
    assert_eq!(wire.0.borrow().sent, [protocol::query_info_report()]);
}

#[test]
fn a_short_info_reply_stops_the_session_before_any_command() {
    let (wire, mut controller) = controller(vec![0xCC, 0x00, 0x00]);

    let error = controller.apply(&LightingSettings::new(Effect::StaticColor)).expect_err("bad reply");

    assert!(matches!(error, LightingError::BadReply), "{error:?}");
    assert_eq!(wire.0.borrow().sent, [protocol::query_info_report()]);
}

#[test]
fn a_session_whose_setup_failed_is_set_up_again_on_the_next_effect() {
    let (wire, mut controller) = controller(info_reply(FO_FIRMWARE));
    let settings = LightingSettings::new(Effect::Pulse);
    // Fail the strip-control report, the last one of the setup.
    wire.0.borrow_mut().fail_at = Some(3);

    let error = controller.apply(&settings).expect_err("failed transfer");
    assert!(matches!(error, LightingError::Io("strip control", _)), "{error:?}");
    wire.0.borrow_mut().sent.clear();

    controller.apply(&settings).expect("retry");
    let mut expected = setup_reports();
    expected.extend([protocol::effect_report(&settings), protocol::apply_report()]);
    assert_eq!(wire.0.borrow().sent, expected);
}
