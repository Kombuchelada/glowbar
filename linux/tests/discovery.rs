//! Which HID devices Glowbar takes for the monitor's lighting controller. The uevent text and
//! descriptors are what sysfs shows for real devices; nothing here opens a device.

use glowbar::hidraw::is_lighting_controller;

/// The lighting controller of an AORUS FO32U2P.
const MONITOR_UEVENT: &str = "\
DRIVER=hid-generic
HID_ID=0003:0000048D:00008295
HID_NAME=ITE Tech. Inc. ITE Device(8595)
HID_PHYS=usb-0000:13:00.0-2.3/input0
HID_UNIQ=
MODALIAS=hid:b0003g0001v0000048Dp00008295
";

/// The lighting controller on a GIGABYTE motherboard: same vendor, same descriptor, and a
/// related command set that Glowbar must not talk to.
const MOTHERBOARD_UEVENT: &str = "\
DRIVER=hid-generic
HID_ID=0003:0000048D:00005702
HID_NAME=ITE Tech. Inc. ITE Device
HID_PHYS=usb-0000:13:00.0-6/input0
HID_UNIQ=
MODALIAS=hid:b0003g0001v0000048Dp00005702
";

/// Usage page 0xFF89 with two feature reports: ID 0x5A (16 bytes) and ID 0xCC (63 bytes).
/// Both devices above report exactly this.
#[rustfmt::skip]
const LIGHTING_DESCRIPTOR: [u8; 46] = [
    0x06, 0x89, 0xFF, 0x09, 0x10, 0xA1, 0x01, 0x85, 0x5A, 0x09, 0x01, 0x15, 0x00, 0x26, 0xFF, 0x00,
    0x75, 0x08, 0x95, 0x10, 0xB1, 0x00, 0xC0, 0x06, 0x89, 0xFF, 0x09, 0xCC, 0xA1, 0x01, 0x85, 0xCC,
    0x09, 0x01, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x3F, 0xB1, 0x00, 0xC0,
];

/// A consumer-control interface (usage page 0x0C, report ID 3), as a second interface of the
/// same USB device would report.
#[rustfmt::skip]
const CONSUMER_CONTROL_DESCRIPTOR: [u8; 25] = [
    0x05, 0x0C, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x03, 0x15, 0x00, 0x26, 0xFF, 0x03, 0x19, 0x00, 0x2A,
    0xFF, 0x03, 0x75, 0x10, 0x95, 0x01, 0x81, 0x00, 0xC0,
];

#[test]
fn takes_the_monitor_lighting_controller() {
    assert!(is_lighting_controller(MONITOR_UEVENT, &LIGHTING_DESCRIPTOR));
}

#[test]
fn leaves_a_motherboard_controller_with_the_same_descriptor_alone() {
    assert!(!is_lighting_controller(MOTHERBOARD_UEVENT, &LIGHTING_DESCRIPTOR));
}

#[test]
fn leaves_another_interface_of_the_monitor_controller_alone() {
    assert!(!is_lighting_controller(MONITOR_UEVENT, &CONSUMER_CONTROL_DESCRIPTOR));
}
