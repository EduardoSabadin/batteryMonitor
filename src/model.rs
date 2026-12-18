//! Backend-independent description of a connected controller.

use std::fmt;

/// Controller family. Drives the short label shown in the overlay and lets
/// backends pick the right report parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    DualSense,
    DualSenseEdge,
    DualShock4,
    Xbox,
    SwitchPro,
    JoyCon,
    /// Anything that exposes a battery and looks like a gamepad but that we
    /// have no specific entry for (only the Linux sysfs backend finds those).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Generic,
}

impl Family {
    /// Short tag for the overlay ("Model" label mode).
    pub fn short(self) -> &'static str {
        match self {
            Family::DualSense => "DS",
            Family::DualSenseEdge => "Edge",
            Family::DualShock4 => "DS4",
            Family::Xbox => "Xbox",
            Family::SwitchPro => "Pro",
            Family::JoyCon => "JC",
            Family::Generic => "Pad",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    Wired,
    Wireless,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charge {
    Discharging,
    Charging,
    /// Plugged in and fully charged.
    Full,
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Controller {
    /// Stable identity (Bluetooth MAC / serial / device path) used to dedupe
    /// the same pad seen by several backends and to track alerts.
    pub key: String,
    pub name: String,
    pub family: Family,
    pub connection: Connection,
    /// 0..=100, `None` when the device reports no usable level.
    pub percent: Option<u8>,
    /// The device only reports coarse steps (e.g. XInput's empty/low/medium/full).
    pub approximate: bool,
    pub charge: Charge,
    /// Which backend produced this reading (for `--list` / debugging).
    pub source: &'static str,
}

impl Controller {
    /// Plugged into power, whether or not it is still charging.
    pub fn plugged(&self) -> bool {
        matches!(self.charge, Charge::Charging | Charge::Full) || self.connection == Connection::Wired
    }

    /// Battery at or below `threshold` and running on battery.
    pub fn is_low(&self, threshold: u8) -> bool {
        !self.plugged() && self.percent.is_some_and(|p| p <= threshold)
    }
}

impl fmt::Display for Controller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let level = match self.percent {
            Some(p) if self.approximate => format!("~{p}%"),
            Some(p) => format!("{p}%"),
            None => "?".into(),
        };
        write!(
            f,
            "{:<28} {:>5}  {:<11} {:<8}  [{} | {}]",
            self.name,
            level,
            format!("{:?}", self.charge),
            format!("{:?}", self.connection),
            self.source,
            self.key
        )
    }
}

/// Normalizes MACs / serials so "00:01:6C:F5:83:69" and "00016cf58369" match.
pub fn normalize_key(raw: &str) -> Option<String> {
    let k: String =
        raw.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect();
    (!k.is_empty() && k.chars().any(|c| c != '0')).then_some(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_normalize() {
        assert_eq!(normalize_key("00:01:6C:f5:83:69"), normalize_key("00016cf58369"));
        assert_eq!(normalize_key("00:00:00:00:00:00"), None);
        assert_eq!(normalize_key(""), None);
    }
}
