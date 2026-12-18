use std::sync::mpsc::Sender;

use eframe::egui;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{MenuItem, ToolTip};

use super::{Command, IconImage};

struct Sni {
    tx: Sender<Command>,
    ctx: egui::Context,
    icon: ksni::Icon,
    tooltip: String,
    overlay_on: bool,
}

impl Sni {
    fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
        self.ctx.request_repaint();
    }
}

fn item(label: &str, cmd: Command) -> MenuItem<Sni> {
    StandardItem {
        label: label.into(),
        activate: Box::new(move |t: &mut Sni| t.send(cmd)),
        ..Default::default()
    }
    .into()
}

impl ksni::Tray for Sni {
    fn id(&self) -> String {
        "battery-monitor".into()
    }

    fn title(&self) -> String {
        "Battery Monitor".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip { title: "Battery Monitor".into(), description: self.tooltip.clone(), ..Default::default() }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(Command::OpenSettings);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            CheckmarkItem {
                label: "Show overlay".into(),
                checked: self.overlay_on,
                activate: Box::new(|t: &mut Sni| t.send(Command::ToggleOverlay)),
                ..Default::default()
            }
            .into(),
            item("Settings…", Command::OpenSettings),
            item("Move overlay", Command::MoveOverlay),
            item("Refresh now", Command::Refresh),
            MenuItem::Separator,
            item("Quit", Command::Quit),
        ]
    }
}

pub struct Tray {
    handle: Handle<Sni>,
}

impl Tray {
    pub fn new(tx: Sender<Command>, ctx: egui::Context, icon: &IconImage) -> Option<Self> {
        // SNI wants ARGB32 in network byte order.
        let data = icon.rgba.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, a]| [a, r, g, b]).collect();
        let icon = ksni::Icon { width: icon.width as i32, height: icon.height as i32, data };
        let sni = Sni { tx, ctx, icon, tooltip: String::new(), overlay_on: true };
        match sni.spawn() {
            Ok(handle) => Some(Self { handle }),
            Err(e) => {
                log::warn!("no tray icon (is a StatusNotifier host running?): {e}");
                None
            }
        }
    }

    pub fn update(&self, tooltip: &str, overlay_on: bool) {
        self.handle.update(|t| {
            t.tooltip = tooltip.to_owned();
            t.overlay_on = overlay_on;
        });
    }
}
