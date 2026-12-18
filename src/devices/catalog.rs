//! Known controllers by USB vendor/product id.
//!
//! Adding a controller that the OS already reports a battery for (Linux
//! power_supply, XInput) usually only needs a line here so it gets a proper
//! name. Controllers that need their raw HID reports parsed also need a
//! driver in `devices/hid/`.

use crate::model::Family;

pub const SONY: u16 = 0x054C;
pub const MICROSOFT: u16 = 0x045E;
pub const NINTENDO: u16 = 0x057E;

pub struct KnownDevice {
    pub vid: u16,
    pub pid: u16,
    pub family: Family,
    pub name: &'static str,
    /// The USB device is a wireless dongle, so USB does not mean "plugged".
    pub dongle: bool,
}

const fn dev(vid: u16, pid: u16, family: Family, name: &'static str) -> KnownDevice {
    KnownDevice { vid, pid, family, name, dongle: false }
}

pub static KNOWN: &[KnownDevice] = &[
    // PlayStation
    dev(SONY, 0x0CE6, Family::DualSense, "DualSense"),
    dev(SONY, 0x0DF2, Family::DualSenseEdge, "DualSense Edge"),
    dev(SONY, 0x05C4, Family::DualShock4, "DualShock 4"),
    dev(SONY, 0x09CC, Family::DualShock4, "DualShock 4 (v2)"),
    KnownDevice { dongle: true, ..dev(SONY, 0x0BA0, Family::DualShock4, "DualShock 4 (adapter)") },
    // Xbox (USB ids and their Bluetooth counterparts)
    dev(MICROSOFT, 0x028E, Family::Xbox, "Xbox 360 Controller"),
    dev(MICROSOFT, 0x02D1, Family::Xbox, "Xbox One Controller"),
    dev(MICROSOFT, 0x02DD, Family::Xbox, "Xbox One Controller"),
    dev(MICROSOFT, 0x02EA, Family::Xbox, "Xbox One S Controller"),
    dev(MICROSOFT, 0x02E0, Family::Xbox, "Xbox One S Controller"),
    dev(MICROSOFT, 0x02FD, Family::Xbox, "Xbox One S Controller"),
    dev(MICROSOFT, 0x0B12, Family::Xbox, "Xbox Series Controller"),
    dev(MICROSOFT, 0x0B13, Family::Xbox, "Xbox Series Controller"),
    dev(MICROSOFT, 0x0B20, Family::Xbox, "Xbox Series Controller"),
    dev(MICROSOFT, 0x0B00, Family::Xbox, "Xbox Elite Series 2"),
    dev(MICROSOFT, 0x0B05, Family::Xbox, "Xbox Elite Series 2"),
    dev(MICROSOFT, 0x0B22, Family::Xbox, "Xbox Elite Series 2"),
    // Nintendo
    dev(NINTENDO, 0x2009, Family::SwitchPro, "Switch Pro Controller"),
    dev(NINTENDO, 0x2006, Family::JoyCon, "Joy-Con (L)"),
    dev(NINTENDO, 0x2007, Family::JoyCon, "Joy-Con (R)"),
];

pub fn lookup(vid: u16, pid: u16) -> Option<&'static KnownDevice> {
    KNOWN.iter().find(|d| d.vid == vid && d.pid == pid)
}
