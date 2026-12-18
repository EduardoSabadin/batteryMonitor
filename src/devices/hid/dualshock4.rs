//! PS4 DualShock 4 (v1, v2 and the USB wireless adapter).
//!
//! Layout from the Linux `hid-playstation` driver: `status[0]` sits at
//! offset 29 of `struct dualshock4_input_report_common`, which starts after
//! the report id over USB (report 0x01) and after two more bytes over
//! Bluetooth (report 0x11).
//! status[0]: bits 0-3 level, bit 4 cable connected.

use hidapi::HidDevice;

use super::{HidDriver, Reading, ps_percent};
use crate::devices::catalog::SONY;
use crate::model::{Charge, Connection, Family};

pub struct DualShock4;

const USB_REPORT: u8 = 0x01;
const USB_STATUS: usize = 1 + 29;
const BT_REPORT: u8 = 0x11;
const BT_STATUS: usize = 3 + 29;
/// Reading the calibration feature report switches Bluetooth to report 0x11.
const FEATURE_CALIBRATION_BT: u8 = 0x05;
const FEATURE_CALIBRATION_BT_LEN: usize = 41;

const CABLE: u8 = 0x10;
const LEVEL_FULL: u8 = 11;

impl HidDriver for DualShock4 {
    fn family(&self) -> Family {
        Family::DualShock4
    }

    fn matches(&self, vid: u16, pid: u16) -> bool {
        vid == SONY && matches!(pid, 0x05C4 | 0x09CC | 0x0BA0)
    }

    fn parse(&self, report: &[u8]) -> Option<Reading> {
        parse(report)
    }

    fn enable_full_reports(&self, dev: &HidDevice) {
        let mut buf = [0u8; FEATURE_CALIBRATION_BT_LEN];
        buf[0] = FEATURE_CALIBRATION_BT;
        if let Err(e) = dev.get_feature_report(&mut buf) {
            log::debug!("dualshock4: feature report 0x05 failed: {e}");
        }
    }
}

pub fn parse(report: &[u8]) -> Option<Reading> {
    let (status, connection) = match *report.first()? {
        // Bluetooth also starts with a short 0x01 report until enabled.
        USB_REPORT if report.len() > USB_STATUS => (report[USB_STATUS], Connection::Wired),
        BT_REPORT if report.len() > BT_STATUS => (report[BT_STATUS], Connection::Wireless),
        _ => return None,
    };
    let level = status & 0x0F;
    let (percent, charge) = if status & CABLE != 0 {
        match level {
            0..=9 => (Some(ps_percent(level)), Charge::Charging),
            10 => (Some(100), Charge::Charging),
            LEVEL_FULL => (Some(100), Charge::Full),
            _ => (None, Charge::Unknown),
        }
    } else {
        (Some(ps_percent(level)), Charge::Discharging)
    };
    // Over USB the pad is on the cable whatever the flag says; over
    // Bluetooth the cable bit tells whether it is also plugged in to charge.
    Some(Reading { percent, charge, connection })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bluetooth_discharging() {
        let mut r = vec![0u8; 78];
        r[0] = BT_REPORT;
        r[BT_STATUS] = 0x01;
        let r = parse(&r).unwrap();
        assert_eq!(
            (r.percent, r.charge, r.connection),
            (Some(15), Charge::Discharging, Connection::Wireless)
        );
    }

    #[test]
    fn usb_charging_and_full() {
        let mut r = vec![0u8; 64];
        r[0] = USB_REPORT;
        r[USB_STATUS] = CABLE | 6;
        assert_eq!(parse(&r).unwrap().percent, Some(65));
        assert_eq!(parse(&r).unwrap().charge, Charge::Charging);
        r[USB_STATUS] = CABLE | LEVEL_FULL;
        assert_eq!(parse(&r).unwrap().charge, Charge::Full);
    }

    #[test]
    fn short_bluetooth_report_ignored() {
        assert_eq!(parse(&[0x01, 0x7f, 0x80, 0x80, 0x80, 0x08, 0, 0, 0, 0]), None);
    }
}
