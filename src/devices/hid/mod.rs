//! Raw HID backend: open the controller and parse its input reports.
//!
//! Used on Windows (where the OS does not expose PlayStation batteries) and,
//! opt-in, on Linux. To support a new controller, add a module implementing
//! [`HidDriver`] and list it in [`DRIVERS`]; parse reports in a pure function
//! so it can be unit-tested with captured bytes.

mod dualsense;
mod dualshock4;

use std::collections::HashSet;
use std::time::{Duration, Instant};

use hidapi::{BusType, DeviceInfo, HidApi, HidDevice};

use super::{Backend, catalog};
use crate::model::{Charge, Connection, Controller, Family, normalize_key};

/// What a driver extracts from one input report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub percent: Option<u8>,
    pub charge: Charge,
    /// Bluetooth vs USB, as told by the report format itself.
    pub connection: Connection,
}

pub trait HidDriver: Sync {
    fn family(&self) -> Family;

    fn matches(&self, vid: u16, pid: u16) -> bool;

    /// Parses an input report (report id in byte 0). `None` if this report
    /// carries no battery information.
    fn parse(&self, report: &[u8]) -> Option<Reading>;

    /// Called when only reports without battery data arrive. Over Bluetooth
    /// PlayStation pads send a reduced report until a feature report is
    /// read; the kernel driver does this on Linux, nobody does on Windows.
    fn enable_full_reports(&self, _dev: &HidDevice) {}
}

static DRIVERS: &[&dyn HidDriver] = &[&dualsense::DualSense, &dualshock4::DualShock4];

/// Vendors to enumerate: only these devices are listed and matched against
/// [`DRIVERS`]. Add the vendor of any new driver here.
const VENDORS: &[u16] = &[catalog::SONY];

const READ_BUDGET: Duration = Duration::from_millis(300);

pub struct HidBackend {
    api: Option<HidApi>,
}

impl HidBackend {
    pub fn new() -> Self {
        // We enumerate per vendor in poll(), skip the initial full scan.
        HidApi::disable_device_discovery();
        let api = HidApi::new().map_err(|e| log::warn!("HID unavailable: {e}")).ok();
        Self { api }
    }
}

impl Backend for HidBackend {
    fn name(&self) -> &'static str {
        "hid"
    }

    fn poll(&mut self, seen: &mut HashSet<String>, out: &mut Vec<Controller>) {
        let Some(api) = self.api.as_mut() else { return };
        api.reset_devices().ok();
        for &vid in VENDORS {
            if let Err(e) = api.add_devices(vid, 0) {
                log::debug!("hid enumerate {vid:04x}: {e}");
            }
        }

        for info in api.device_list() {
            let Some(driver) = DRIVERS.iter().find(|d| d.matches(info.vendor_id(), info.product_id())) else {
                continue;
            };
            // One HID device can expose several top-level collections; we
            // only want the gamepad one (usage page 1 = generic desktop,
            // usage 5 = gamepad, 4 = joystick). 0 means "not reported".
            if info.usage_page() != 0 && !(info.usage_page() == 1 && matches!(info.usage(), 4 | 5)) {
                continue;
            }
            let key = device_key(info);
            if seen.contains(&key) {
                continue;
            }
            match read_controller(api, info, *driver) {
                Some(reading) => {
                    seen.insert(key.clone());
                    out.push(to_controller(info, key, *driver, reading));
                }
                None => log::debug!("hid: no battery reading from {:?}", info.path()),
            }
        }
    }
}

fn device_key(info: &DeviceInfo) -> String {
    info.serial_number().and_then(normalize_key).unwrap_or_else(|| info.path().to_string_lossy().into_owned())
}

fn read_controller(api: &HidApi, info: &DeviceInfo, driver: &dyn HidDriver) -> Option<Reading> {
    let dev = info.open_device(api).map_err(|e| log::debug!("hid open {:?}: {e}", info.path())).ok()?;
    let mut buf = [0u8; 128];
    let deadline = Instant::now() + READ_BUDGET;
    let mut asked_full = false;
    while Instant::now() < deadline {
        let n = dev.read_timeout(&mut buf, 100).ok()?;
        if n == 0 {
            continue;
        }
        if let Some(r) = driver.parse(&buf[..n]) {
            return Some(r);
        }
        if !asked_full {
            driver.enable_full_reports(&dev);
            asked_full = true;
        }
    }
    None
}

fn to_controller(info: &DeviceInfo, key: String, driver: &dyn HidDriver, r: Reading) -> Controller {
    let known = catalog::lookup(info.vendor_id(), info.product_id());
    let connection = match (r.connection, info.bus_type()) {
        (Connection::Unknown, BusType::Bluetooth) => Connection::Wireless,
        (Connection::Unknown, BusType::Usb) => Connection::Wired,
        (c, _) if known.is_some_and(|k| k.dongle) && c == Connection::Wired => Connection::Wireless,
        (c, _) => c,
    };
    Controller {
        key,
        name: known
            .map(|k| k.name.to_owned())
            .or_else(|| info.product_string().map(str::to_owned))
            .unwrap_or_else(|| "Controller".into()),
        family: known.map_or(driver.family(), |k| k.family),
        connection,
        percent: r.percent,
        approximate: false,
        charge: r.charge,
        source: "hid",
    }
}

/// PlayStation pads pack the level in the low nibble as 0..=10 and the
/// kernel reports `level * 10 + 5` (the pad rounds down), capped at 100.
fn ps_percent(level: u8) -> u8 {
    (level * 10 + 5).min(100)
}
