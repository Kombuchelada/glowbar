//! Finds the lighting controller in sysfs and carries feature reports over its hidraw node.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use crate::controller::{FeatureReports, LightingError};
use crate::protocol::{PRODUCT_ID, REPORT_ID, REPORT_LENGTH, Report, USAGE_PAGE, VENDOR_ID};

/// A lighting controller found in sysfs, not yet opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerNode {
    /// The device node, such as `/dev/hidraw3`.
    pub path: PathBuf,
    /// The name the device reports.
    pub name: String,
}

/// Whether a HID device is the monitor's lighting controller, given the `uevent` and
/// `report_descriptor` sysfs files of the device behind a hidraw node.
///
/// The USB IDs alone aren't enough to go on, and neither is the descriptor: motherboard
/// lighting controllers from the same vendor have the same descriptor under another product ID.
pub fn is_lighting_controller(uevent: &str, report_descriptor: &[u8]) -> bool {
    hid_id(uevent) == Some((VENDOR_ID.into(), PRODUCT_ID.into())) && has_lighting_report(report_descriptor)
}

/// The vendor and product IDs from a `HID_ID=<bus>:<vendor>:<product>` uevent line.
fn hid_id(uevent: &str) -> Option<(u32, u32)> {
    let value = uevent_value(uevent, "HID_ID")?;
    let mut parts = value.split(':').skip(1).map(|part| u32::from_str_radix(part, 16).ok());
    Some((parts.next()??, parts.next()??))
}

fn uevent_value<'a>(uevent: &'a str, key: &str) -> Option<&'a str> {
    uevent.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
}

/// Whether a HID report descriptor declares the lighting usage page and report ID.
fn has_lighting_report(descriptor: &[u8]) -> bool {
    const GLOBAL_USAGE_PAGE: u8 = 0x04;
    const GLOBAL_REPORT_ID: u8 = 0x84;
    let (mut usage_page, mut report_id) = (false, false);
    let mut rest = descriptor;
    while let Some((&prefix, tail)) = rest.split_first() {
        // A long item: one length byte, one tag byte, then the data.
        if prefix == 0xFE {
            let Some(&length) = tail.first() else { break };
            rest = tail.get(2 + usize::from(length)..).unwrap_or(&[]);
            continue;
        }
        // A short item: the low two bits of the prefix give the data size.
        let size = [0, 1, 2, 4][usize::from(prefix & 0x03)];
        let Some(data) = tail.get(..size) else { break };
        let value = data.iter().rev().fold(0u32, |value, &byte| value << 8 | u32::from(byte));
        match prefix & 0xFC {
            GLOBAL_USAGE_PAGE => usage_page |= value == u32::from(USAGE_PAGE),
            GLOBAL_REPORT_ID => report_id |= value == u32::from(REPORT_ID),
            _ => {}
        }
        rest = &tail[size..];
    }
    usage_page && report_id
}

/// Lists the lighting controllers that are plugged in. Reads sysfs only: it opens no device
/// and sends nothing over USB.
pub fn find_controllers() -> io::Result<Vec<ControllerNode>> {
    let entries = match fs::read_dir("/sys/class/hidraw") {
        Ok(entries) => entries,
        // No hidraw devices at all, or a kernel without hidraw.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        let device = entry.path().join("device");
        // A device that vanishes mid-scan just isn't listed.
        let (Ok(uevent), Ok(descriptor)) = (fs::read_to_string(device.join("uevent")), fs::read(device.join("report_descriptor"))) else {
            continue;
        };
        if is_lighting_controller(&uevent, &descriptor) {
            found.push(ControllerNode {
                path: Path::new("/dev").join(entry.file_name()),
                name: uevent_value(&uevent, "HID_NAME").unwrap_or("Monitor").to_owned(),
            });
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

/// An opened hidraw node.
pub struct HidrawDevice {
    file: File,
}

impl HidrawDevice {
    pub fn open(node: &ControllerNode) -> Result<HidrawDevice, LightingError> {
        match OpenOptions::new().read(true).write(true).open(&node.path) {
            Ok(file) => Ok(HidrawDevice { file }),
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => Err(LightingError::PermissionDenied(node.path.clone())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Err(LightingError::NoController),
            Err(error) => Err(LightingError::Io("open", error)),
        }
    }

    /// Runs a hidraw feature-report ioctl (`HIDIOCSFEATURE` is number 6, `HIDIOCGFEATURE` 7)
    /// on a report-sized buffer, and returns the number of bytes transferred.
    fn feature_ioctl(&self, number: u32, buffer: &mut Report) -> io::Result<usize> {
        // Both are _IOWR('H', number, char[length]) in <linux/hidraw.h>.
        let request = libc::_IOWR::<Report>(u32::from(b'H'), number);
        // SAFETY: the descriptor is open for the life of `self`, and the kernel reads and
        // writes at most REPORT_LENGTH bytes, the size encoded in the request, of `buffer`.
        let result = unsafe { libc::ioctl(self.file.as_raw_fd(), request, buffer.as_mut_ptr()) };
        if result < 0 { Err(io::Error::last_os_error()) } else { Ok(result as usize) }
    }
}

impl FeatureReports for HidrawDevice {
    fn set_feature(&mut self, report: &Report) -> io::Result<()> {
        let mut buffer = *report;
        self.feature_ioctl(6, &mut buffer).map(drop)
    }

    fn get_feature(&mut self, report_id: u8) -> io::Result<Vec<u8>> {
        // The kernel takes the report ID from the first byte and writes the report over it.
        let mut buffer = [0u8; REPORT_LENGTH];
        buffer[0] = report_id;
        let length = self.feature_ioctl(7, &mut buffer)?;
        Ok(buffer[..length.min(REPORT_LENGTH)].to_vec())
    }
}
