//! Linux: read the batteries the kernel drivers publish under
//! `/sys/class/power_supply`.
//!
//! Every HID driver that knows a controller's battery (hid-playstation,
//! hid-sony, hid-nintendo, xpadneo, hid-steam...) registers a power_supply
//! whose `device` link points at the HID device, named `BUS:VID:PID.N`.
//! We keep the ones that are in the catalog or that expose a joystick node,
//! which skips laptop batteries, USB-C ports, mice and keyboards.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Backend, catalog};
use crate::model::{Charge, Connection, Controller, Family, normalize_key};

const POWER_SUPPLY: &str = "/sys/class/power_supply";

const BUS_USB: u16 = 0x0003;
const BUS_BLUETOOTH: u16 = 0x0005;

pub struct SysfsBackend {
    root: PathBuf,
}

impl SysfsBackend {
    pub fn new() -> Self {
        Self { root: PathBuf::from(POWER_SUPPLY) }
    }
}

impl Backend for SysfsBackend {
    fn name(&self) -> &'static str {
        "sysfs"
    }

    fn poll(&mut self, seen: &mut HashSet<String>, out: &mut Vec<Controller>) {
        let Ok(entries) = fs::read_dir(&self.root) else { return };
        for entry in entries.flatten() {
            if let Some(c) = read_supply(&entry.path())
                && seen.insert(c.key.clone())
            {
                out.push(c);
            }
        }
    }
}

fn read(path: &Path, file: &str) -> Option<String> {
    fs::read_to_string(path.join(file)).ok().map(|s| s.trim().to_owned())
}

/// Parses a HID device directory name: "0005:054C:05C4.0006".
fn parse_hid_id(name: &str) -> Option<(u16, u16, u16)> {
    let (ids, _instance) = name.split_once('.')?;
    let mut parts = ids.split(':');
    let bus = u16::from_str_radix(parts.next()?, 16).ok()?;
    let vid = u16::from_str_radix(parts.next()?, 16).ok()?;
    let pid = u16::from_str_radix(parts.next()?, 16).ok()?;
    parts.next().is_none().then_some((bus, vid, pid))
}

fn has_joystick_node(hid_dev: &Path) -> bool {
    let Ok(inputs) = fs::read_dir(hid_dev.join("input")) else { return false };
    inputs.flatten().any(|input| {
        fs::read_dir(input.path())
            .map(|mut it| it.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with("js"))))
            .unwrap_or(false)
    })
}

fn uevent_value(hid_dev: &Path, key: &str) -> Option<String> {
    let uevent = fs::read_to_string(hid_dev.join("uevent")).ok()?;
    uevent.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(str::to_owned)
}

fn read_supply(supply: &Path) -> Option<Controller> {
    if read(supply, "type")? != "Battery" {
        return None;
    }
    let hid_dev = fs::canonicalize(supply.join("device")).ok()?;
    let (bus, vid, pid) = parse_hid_id(&hid_dev.file_name()?.to_string_lossy())?;

    let known = catalog::lookup(vid, pid);
    if known.is_none() && !has_joystick_node(&hid_dev) {
        return None;
    }

    // Bluetooth pads report "Discharging" when not plugged. A USB connection
    // means wired unless the USB device is a wireless dongle.
    let connection = match bus {
        BUS_BLUETOOTH => Connection::Wireless,
        BUS_USB if known.is_some_and(|k| k.dongle) => Connection::Wireless,
        BUS_USB => Connection::Wired,
        _ => Connection::Unknown,
    };

    let (percent, approximate) = match read(supply, "capacity").and_then(|c| c.parse::<u8>().ok()) {
        Some(p) => (Some(p.min(100)), false),
        None => (read(supply, "capacity_level").and_then(|l| level_to_percent(&l)), true),
    };

    let charge = match read(supply, "status").as_deref() {
        Some("Discharging") => Charge::Discharging,
        Some("Charging") => Charge::Charging,
        Some("Full") => Charge::Full,
        // "Not charging": plugged but not taking charge, closest is Full.
        Some("Not charging") => Charge::Full,
        _ => Charge::Unknown,
    };

    let key = uevent_value(&hid_dev, "HID_UNIQ")
        .and_then(|u| normalize_key(&u))
        .unwrap_or_else(|| supply.file_name().unwrap_or_default().to_string_lossy().into_owned());

    let name = known
        .map(|k| k.name.to_owned())
        .or_else(|| uevent_value(&hid_dev, "HID_NAME"))
        .unwrap_or_else(|| format!("{vid:04x}:{pid:04x}"));

    Some(Controller {
        key,
        name,
        family: known.map_or(Family::Generic, |k| k.family),
        connection,
        percent,
        approximate,
        charge,
        source: "sysfs",
    })
}

/// Drivers that only know coarse levels (e.g. xpadneo) publish `capacity_level`.
fn level_to_percent(level: &str) -> Option<u8> {
    Some(match level {
        "Critical" => 5,
        "Low" => 20,
        "Normal" => 55,
        "High" => 80,
        "Full" => 100,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hid_ids() {
        assert_eq!(parse_hid_id("0005:054C:05C4.0006"), Some((5, 0x054C, 0x05C4)));
        assert_eq!(parse_hid_id("0003:045E:0B12.001A"), Some((3, 0x045E, 0x0B12)));
        assert_eq!(parse_hid_id("PNP0C0A:00"), None);
        assert_eq!(parse_hid_id("USBC000:00"), None);
    }
}
