//! Monitor layout of the desktop. eframe only reports the size of the
//! monitor a window is on, not where it sits in the virtual desktop, which is
//! needed to place the overlay on a monitor other than the one at (0, 0).

use eframe::egui::{Pos2, Rect, pos2, vec2};

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    /// Stable name (X11 output such as "HDMI-0", Windows device such as
    /// "\\.\DISPLAY2") used to remember which monitor the overlay is on.
    pub name: String,
    /// Area in the virtual desktop, in physical pixels.
    pub rect: Rect,
    pub primary: bool,
}

/// Monitors of the desktop. Empty when the platform gives no layout (e.g.
/// Wayland); callers then fall back to a single monitor at the origin.
pub fn list() -> Vec<Monitor> {
    let mut monitors = platform::list();
    // Leftmost first, so "first" is predictable when no primary is set.
    monitors
        .sort_by(|a, b| a.rect.min.x.total_cmp(&b.rect.min.x).then(a.rect.min.y.total_cmp(&b.rect.min.y)));
    monitors
}

/// Global pointer state, independent of which window has the pointer.
#[derive(Debug, Clone, Copy)]
pub struct Pointer {
    /// Position in the virtual desktop, in physical pixels.
    pub pos: Pos2,
    pub primary_down: bool,
}

pub fn pointer() -> Option<Pointer> {
    platform::pointer()
}

/// The monitor named `name`, else the primary, else the first.
pub fn find<'a>(monitors: &'a [Monitor], name: Option<&str>) -> Option<&'a Monitor> {
    name.and_then(|n| monitors.iter().find(|m| m.name == n))
        .or_else(|| monitors.iter().find(|m| m.primary))
        .or_else(|| monitors.first())
}

/// The monitor containing `p`, else the one nearest to it.
pub fn at(monitors: &[Monitor], p: Pos2) -> Option<&Monitor> {
    monitors.iter().find(|m| m.rect.contains(p)).or_else(|| {
        monitors.iter().min_by(|a, b| a.rect.distance_sq_to_pos(p).total_cmp(&b.rect.distance_sq_to_pos(p)))
    })
}

#[allow(dead_code)]
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

#[cfg(target_os = "linux")]
mod platform {
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::ConnectionExt as _;
    use x11rb::protocol::xproto::ConnectionExt as _;

    use std::sync::OnceLock;

    use eframe::egui::pos2;
    use x11rb::rust_connection::RustConnection;

    use super::{Monitor, Pointer, rect};

    /// One connection for the process; reconnecting per call costs a round trip setup.
    fn conn() -> Option<&'static (RustConnection, usize)> {
        static CONN: OnceLock<Option<(RustConnection, usize)>> = OnceLock::new();
        CONN.get_or_init(|| x11rb::connect(None).map_err(|e| log::debug!("no X11 connection: {e}")).ok())
            .as_ref()
    }

    pub fn pointer() -> Option<Pointer> {
        let (conn, screen) = conn()?;
        let root = conn.setup().roots[*screen].root;
        let r = conn.query_pointer(root).ok()?.reply().ok()?;
        Some(Pointer {
            pos: pos2(r.root_x.into(), r.root_y.into()),
            primary_down: r.mask.contains(x11rb::protocol::xproto::KeyButMask::BUTTON1),
        })
    }

    pub fn list() -> Vec<Monitor> {
        match query() {
            Ok(m) => m,
            Err(e) => {
                log::debug!("no X11 monitor layout: {e}");
                Vec::new()
            }
        }
    }

    fn query() -> Result<Vec<Monitor>, Box<dyn std::error::Error>> {
        let (conn, screen) = conn().ok_or("no X11 connection")?;
        let root = conn.setup().roots[*screen].root;
        let reply = conn.randr_get_monitors(root, true)?.reply()?;
        let mut out = Vec::new();
        for m in reply.monitors {
            let name = conn
                .get_atom_name(m.name)?
                .reply()
                .map(|r| String::from_utf8_lossy(&r.name).into_owned())
                .unwrap_or_else(|_| format!("monitor-{}", m.name));
            out.push(Monitor {
                name,
                rect: rect(m.x.into(), m.y.into(), m.width.into(), m.height.into()),
                primary: m.primary,
            });
        }
        Ok(out)
    }
}

#[cfg(windows)]
mod platform {
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    use windows::core::BOOL;

    use eframe::egui::pos2;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};

    use super::{Monitor, Pointer, rect};

    const MONITORINFOF_PRIMARY: u32 = 1;

    pub fn pointer() -> Option<Pointer> {
        let mut p = windows::Win32::Foundation::POINT::default();
        unsafe { GetCursorPos(&mut p) }.ok()?;
        // High bit set: the button is down right now.
        let down = unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } < 0;
        Some(Pointer { pos: pos2(p.x as f32, p.y as f32), primary_down: down })
    }

    pub fn list() -> Vec<Monitor> {
        let mut out: Vec<Monitor> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(callback), LPARAM(&mut out as *mut _ as isize));
        }
        out
    }

    unsafe extern "system" fn callback(hmon: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let out = unsafe { &mut *(data.0 as *mut Vec<Monitor>) };
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(hmon, &mut info as *mut _ as *mut _) }.as_bool() {
            let r = info.monitorInfo.rcMonitor;
            let len = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
            out.push(Monitor {
                name: String::from_utf16_lossy(&info.szDevice[..len]),
                rect: rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32),
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        true.into()
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod platform {
    pub fn list() -> Vec<super::Monitor> {
        Vec::new()
    }

    pub fn pointer() -> Option<super::Pointer> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> Vec<Monitor> {
        vec![
            Monitor { name: "eDP".into(), rect: rect(0.0, 0.0, 1920.0, 1080.0), primary: false },
            Monitor { name: "HDMI".into(), rect: rect(1920.0, 0.0, 1920.0, 1080.0), primary: true },
        ]
    }

    #[test]
    fn finds_by_name_then_primary() {
        let m = two();
        assert_eq!(find(&m, Some("eDP")).unwrap().name, "eDP");
        assert_eq!(find(&m, Some("gone")).unwrap().name, "HDMI");
        assert_eq!(find(&m, None).unwrap().name, "HDMI");
    }

    #[test]
    fn monitor_at_point() {
        let m = two();
        assert_eq!(at(&m, pos2(2500.0, 10.0)).unwrap().name, "HDMI");
        assert_eq!(at(&m, pos2(100.0, 10.0)).unwrap().name, "eDP");
        // Off-screen: nearest.
        assert_eq!(at(&m, pos2(5000.0, 10.0)).unwrap().name, "HDMI");
    }
}
