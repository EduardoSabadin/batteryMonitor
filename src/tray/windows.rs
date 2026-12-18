use std::sync::mpsc::Sender;

use eframe::egui;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::{Command, IconImage};

pub struct Tray {
    icon: TrayIcon,
    toggle: CheckMenuItem,
}

fn command_for(id: &str) -> Option<Command> {
    Some(match id {
        "toggle" => Command::ToggleOverlay,
        "settings" => Command::OpenSettings,
        "move" => Command::MoveOverlay,
        "refresh" => Command::Refresh,
        "quit" => Command::Quit,
        _ => return None,
    })
}

impl Tray {
    /// Must be called on the thread running the event loop.
    pub fn new(tx: Sender<Command>, ctx: egui::Context, icon: &IconImage) -> Option<Self> {
        let toggle = CheckMenuItem::with_id("toggle", "Show overlay", true, true, None);
        let menu = Menu::new();
        let built = menu.append_items(&[
            &toggle,
            &MenuItem::with_id("settings", "Settings…", true, None),
            &MenuItem::with_id("move", "Move overlay", true, None),
            &MenuItem::with_id("refresh", "Refresh now", true, None),
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id("quit", "Quit", true, None),
        ]);
        if let Err(e) = built {
            log::warn!("tray menu: {e}");
        }

        let (menu_tx, menu_ctx) = (tx.clone(), ctx.clone());
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some(cmd) = command_for(e.id().0.as_str()) {
                let _ = menu_tx.send(cmd);
                menu_ctx.request_repaint();
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                let _ = tx.send(Command::OpenSettings);
                ctx.request_repaint();
            }
        }));

        let image = tray_icon::Icon::from_rgba(icon.rgba.clone(), icon.width, icon.height).ok()?;
        match TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Battery Monitor")
            .with_icon(image)
            .build()
        {
            Ok(icon) => Some(Self { icon, toggle }),
            Err(e) => {
                log::warn!("no tray icon: {e}");
                None
            }
        }
    }

    pub fn update(&self, tooltip: &str, overlay_on: bool) {
        // Windows caps tooltips at 128 chars.
        let tooltip: String = tooltip.chars().take(127).collect();
        let _ =
            self.icon.set_tooltip(Some(if tooltip.is_empty() { "Battery Monitor".into() } else { tooltip }));
        self.toggle.set_checked(overlay_on);
    }
}
