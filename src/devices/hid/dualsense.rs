//! PS5 DualSense / DualSense Edge.
//!
//! Layout from the Linux `hid-playstation` driver: the status byte sits at
//! offset 52 of `struct dualsense_input_report`, which starts right after the
//! report id over USB (report 0x01, 64 bytes) and after a further tag byte
//! over Bluetooth (report 0x31, 78 bytes).
//! status: bits 0-3 level (0..=10), bits 4-7 charging state.

use hidapi::HidDevice;

use super::{HidDriver, Reading, ps_percent};
use crate::devices::catalog::SONY;
use crate::model::{Charge, Connection, Family};

pub struct DualSense;

const USB_REPORT: u8 = 0x01;
const USB_STATUS: usize = 1 + 52;
const BT_REPORT: u8 = 0x31;
const BT_STATUS: usize = 2 + 52;
/// Reading the calibration feature report switches Bluetooth to report 0x31.
const FEATURE_CALIBRATION: u8 = 0x05;

impl HidDriver for DualSense {
    fn family(&self) -> Family {
        Family::DualSense
    }

    fn matches(&self, vid: u16, pid: u16) -> bool {
        vid == SONY && matches!(pid, 0x0CE6 | 0x0DF2)
    }

    fn parse(&self, report: &[u8]) -> Option<Reading> {
        parse(report)
    }

    fn enable_full_reports(&self, dev: &HidDevice) {
        let mut buf = [0u8; 41];
        buf[0] = FEATURE_CALIBRATION;
        if let Err(e) = dev.get_feature_report(&mut buf) {
            log::debug!("dualsense: feature report 0x05 failed: {e}");
        }
    }
}

pub fn parse(report: &[u8]) -> Option<Reading> {
    let (status, connection) = match *report.first()? {
        // A Bluetooth "simple" report is also id 0x01 but only ~10 bytes.
        USB_REPORT if report.len() > USB_STATUS => (report[USB_STATUS], Connection::Wired),
        BT_REPORT if report.len() > BT_STATUS => (report[BT_STATUS], Connection::Wireless),
        _ => return None,
    };
    let level = status & 0x0F;
    let (percent, charge) = match status >> 4 {
        0x0 => (Some(ps_percent(level)), Charge::Discharging),
        0x1 => (Some(ps_percent(level)), Charge::Charging),
        0x2 => (Some(100), Charge::Full),
        // 0xA/0xB: voltage or temperature out of range, 0xF: charging error.
        _ => (None, Charge::Unknown),
    };
    Some(Reading { percent, charge, connection })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usb(status: u8) -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[0] = USB_REPORT;
        r[USB_STATUS] = status;
        r
    }

    #[test]
    fn usb_charging() {
        let r = parse(&usb(0x17)).unwrap();
        assert_eq!((r.percent, r.charge, r.connection), (Some(75), Charge::Charging, Connection::Wired));
    }

    #[test]
    fn usb_full() {
        assert_eq!(parse(&usb(0x2A)).unwrap().charge, Charge::Full);
    }

    #[test]
    fn bluetooth_discharging() {
        let mut r = vec![0u8; 78];
        r[0] = BT_REPORT;
        r[BT_STATUS] = 0x02;
        let r = parse(&r).unwrap();
        assert_eq!(
            (r.percent, r.charge, r.connection),
            (Some(25), Charge::Discharging, Connection::Wireless)
        );
    }

    #[test]
    fn bluetooth_simple_report_has_no_battery() {
        assert_eq!(parse(&[0x01, 0x80, 0x80, 0x80, 0x80, 0x08, 0, 0, 0, 0]), None);
    }

    #[test]
    fn error_state() {
        assert_eq!(parse(&usb(0xA3)).unwrap().percent, None);
    }
}
