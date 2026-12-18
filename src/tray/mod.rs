//! System tray icon. Linux uses StatusNotifierItem over D-Bus (ksni, no GTK
//! needed); Windows uses the notification area (tray-icon). Both send
//! [`Command`]s to the app and wake its event loop.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::Tray;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::Tray;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    ToggleOverlay,
    OpenSettings,
    MoveOverlay,
    Refresh,
    Quit,
}

/// RGBA icon shared by the window and the tray.
pub struct IconImage {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl IconImage {
    pub fn load() -> Self {
        Self::decode(include_bytes!("../../assets/icon.png")).unwrap_or_else(|e| {
            log::warn!("bad embedded icon: {e}");
            Self { rgba: [0, 120, 215, 255].repeat(32 * 32), width: 32, height: 32 }
        })
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder
            .set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
        let mut buf = vec![0; reader.output_buffer_size().ok_or("icon too large")?];
        let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
        if info.color_type != png::ColorType::Rgba {
            return Err(format!("unexpected color type {:?}", info.color_type));
        }
        buf.truncate(info.buffer_size());
        Ok(Self { rgba: buf, width: info.width, height: info.height })
    }
}
