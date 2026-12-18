//! User settings, stored as TOML in the platform config directory
//! (`~/.config/battery-monitor/config.toml`, `%APPDATA%\battery-monitor\config\config.toml`).

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayMode {
    Percent,
    IconAndPercent,
    Icon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelMode {
    None,
    /// P1, P2... only when more than one controller is connected.
    Player,
    /// DS, DS4, Xbox...
    Model,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    Horizontal,
    Vertical,
}

/// Where the overlay sits, as fractions of a monitor so it survives
/// resolution changes. The anchor is the corner nearest to where the user
/// dropped it, so the overlay grows away from the screen edge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Position {
    /// Monitor name (e.g. "HDMI-0"); the primary monitor when unset or unplugged.
    pub monitor: Option<String>,
    pub anchor_right: bool,
    pub anchor_bottom: bool,
    /// Fraction of the monitor width of the anchored edge.
    pub x: f32,
    /// Fraction of the monitor height of the anchored edge.
    pub y: f32,
}

impl Default for Position {
    fn default() -> Self {
        Self { monitor: None, anchor_right: true, anchor_bottom: false, x: 0.99, y: 0.015 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub display: DisplayMode,
    pub label: LabelMode,
    pub layout: Layout,
    /// Overlay zoom, 1.0 = default size.
    pub scale: f32,
    pub show_background: bool,
    pub background_opacity: u8,
    pub text_color: [u8; 3],
    /// Color text and icon green/amber/red by level instead of `text_color`.
    pub color_by_level: bool,
    /// Hide the overlay when no controller is connected.
    pub auto_hide: bool,
    pub low_threshold: u8,
    pub blink_on_low: bool,
    pub notify_on_low: bool,
    pub poll_interval_secs: u64,
    pub position: Position,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            display: DisplayMode::IconAndPercent,
            label: LabelMode::Player,
            layout: Layout::Horizontal,
            scale: 1.0,
            show_background: true,
            background_opacity: 170,
            text_color: [235, 235, 235],
            color_by_level: true,
            auto_hide: true,
            low_threshold: 20,
            blink_on_low: true,
            notify_on_low: true,
            poll_interval_secs: 5,
            position: Position::default(),
        }
    }
}

impl Config {
    pub const MIN_POLL_SECS: u64 = 1;
    pub const MAX_POLL_SECS: u64 = 120;

    pub fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "battery-monitor").map(|d| d.config_dir().join("config.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else { return Self::default() };
        match fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Config>(&text) {
                Ok(cfg) => cfg.sanitized(),
                Err(e) => {
                    log::warn!("{}: {e}; using defaults", path.display());
                    // Keep the broken file around instead of overwriting it on next save.
                    let _ = fs::rename(&path, path.with_extension("toml.bad"));
                    Self::default()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => {
                log::warn!("{}: {e}; using defaults", path.display());
                Self::default()
            }
        }
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        let result = (|| -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
            // Write then rename, so a crash never leaves a half-written file.
            let tmp = path.with_extension("toml.tmp");
            fs::write(&tmp, text)?;
            fs::rename(&tmp, &path)
        })();
        if let Err(e) = result {
            log::error!("saving {}: {e}", path.display());
        }
    }

    fn sanitized(mut self) -> Self {
        self.scale = if self.scale.is_finite() { self.scale.clamp(0.5, 3.0) } else { 1.0 };
        self.low_threshold = self.low_threshold.min(100);
        self.poll_interval_secs = self.poll_interval_secs.clamp(Self::MIN_POLL_SECS, Self::MAX_POLL_SECS);
        let p = &mut self.position;
        p.x = if p.x.is_finite() { p.x.clamp(0.0, 1.0) } else { Position::default().x };
        p.y = if p.y.is_finite() { p.y.clamp(0.0, 1.0) } else { Position::default().y };
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let cfg = Config::default();
        let text = toml::to_string_pretty(&cfg).unwrap();
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), cfg);
    }

    #[test]
    fn partial_file_uses_defaults() {
        let cfg: Config = toml::from_str("scale = 9.0\nauto_hide = false").unwrap();
        let cfg = cfg.sanitized();
        assert_eq!(cfg.scale, 3.0);
        assert!(!cfg.auto_hide);
        assert_eq!(cfg.low_threshold, 20);
    }
}
