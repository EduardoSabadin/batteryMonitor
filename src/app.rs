//! The eframe application: the root viewport is the overlay itself (a
//! transparent, click-through, always-on-top window); settings open in a
//! second viewport.

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui::{self, Pos2, Vec2, ViewportCommand, pos2, vec2};

use crate::alerts::{self, Alerts};
use crate::config::{Config, Position};
use crate::devices::{Monitor, Scanner};
use crate::model::Controller;
use crate::overlay;
use crate::settings::{self, SettingsWindow};
use crate::tray::{Command, IconImage, Tray};

pub fn viewport(icon: &IconImage) -> egui::ViewportBuilder {
    let builder = egui::ViewportBuilder::default()
        .with_title("Battery Monitor")
        .with_app_id("battery-monitor")
        .with_icon(egui::IconData { rgba: icon.rgba.clone(), width: icon.width, height: icon.height })
        .with_inner_size([120.0, 32.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_has_shadow(false)
        .with_resizable(false)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        .with_taskbar(false)
        .with_active(false);
    // Outside the window manager: no taskbar entry, never takes focus,
    // stays above fullscreen windows, visible on every workspace.
    #[cfg(target_os = "linux")]
    let builder = builder.with_override_redirect(true).with_window_type(egui::X11WindowType::Notification);
    builder
}

#[derive(Default)]
struct Edit {
    /// Where the window should be, in screen points, once the user dragged it.
    pos: Option<Pos2>,
    /// Pointer position inside the window where the drag started.
    grab: Option<Pos2>,
}

pub struct App {
    cfg: Config,
    saved: Config,
    controllers: Vec<Controller>,
    updates: Receiver<Vec<Controller>>,
    commands: Receiver<Command>,
    monitor: Monitor,
    tray: Option<Tray>,
    tray_state: (String, bool),
    overlay_on: bool,
    settings: Option<SettingsWindow>,
    edit: Option<Edit>,
    alerts: Alerts,
    started: Instant,
    /// Last values sent to the window, to only send changes.
    win_visible: bool,
    win_size: Vec2,
    win_pos: Option<Pos2>,
    #[cfg(windows)]
    last_topmost: Instant,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, cfg: Config, scanner: Scanner, icon: &IconImage) -> Self {
        let ctx = cc.egui_ctx.clone();
        ctx.set_theme(egui::Theme::Dark);

        let (update_tx, updates) = mpsc::channel();
        let monitor_ctx = ctx.clone();
        let monitor = Monitor::spawn(scanner, Duration::from_secs(cfg.poll_interval_secs), move |list| {
            let _ = update_tx.send(list);
            monitor_ctx.request_repaint();
        });

        let (cmd_tx, commands) = mpsc::channel();
        let tray = Tray::new(cmd_tx, ctx, icon);

        Self {
            saved: cfg.clone(),
            cfg,
            controllers: Vec::new(),
            updates,
            commands,
            monitor,
            tray,
            tray_state: (String::new(), true),
            overlay_on: true,
            settings: None,
            edit: None,
            alerts: Alerts::default(),
            started: Instant::now(),
            win_visible: true,
            win_size: Vec2::ZERO,
            win_pos: None,
            #[cfg(windows)]
            last_topmost: Instant::now(),
        }
        .with_settings_if_no_tray()
    }

    /// Without a tray there is no other way in, so start with settings open.
    fn with_settings_if_no_tray(mut self) -> Self {
        if self.tray.is_none() {
            self.settings = Some(SettingsWindow::new());
        }
        self
    }

    fn handle(&mut self, ctx: &egui::Context, cmd: Command) {
        match cmd {
            Command::ToggleOverlay => self.overlay_on = !self.overlay_on,
            Command::OpenSettings => {
                if self.settings.is_none() {
                    self.settings = Some(SettingsWindow::new());
                }
                ctx.send_viewport_cmd_to(settings_id(), ViewportCommand::Focus);
            }
            Command::MoveOverlay => self.start_edit(ctx),
            Command::Refresh => self.monitor.refresh(),
            Command::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
        }
    }

    fn start_edit(&mut self, ctx: &egui::Context) {
        self.overlay_on = true;
        self.edit = Some(Edit::default());
        ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(false));
    }

    fn finish_edit(&mut self, ctx: &egui::Context, monitor: Vec2) {
        let Some(edit) = self.edit.take() else { return };
        ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(true));
        let Some(pos) = edit.pos else { return };
        let size = self.win_size;
        let center = pos + size / 2.0;
        let anchor_right = center.x > monitor.x / 2.0;
        let anchor_bottom = center.y > monitor.y / 2.0;
        let edge_x = if anchor_right { pos.x + size.x } else { pos.x };
        let edge_y = if anchor_bottom { pos.y + size.y } else { pos.y };
        self.cfg.position = Position {
            anchor_right,
            anchor_bottom,
            x: (edge_x / monitor.x).clamp(0.0, 1.0),
            y: (edge_y / monitor.y).clamp(0.0, 1.0),
        };
        self.save();
    }

    fn save(&mut self) {
        if self.cfg != self.saved {
            self.cfg.save();
            self.saved = self.cfg.clone();
        }
    }

    fn sync_tray(&mut self) {
        let Some(tray) = &self.tray else { return };
        let tooltip = if self.controllers.is_empty() {
            "No controller connected".to_owned()
        } else {
            self.controllers
                .iter()
                .map(|c| match c.percent {
                    Some(p) => format!("{}: {}{p}%", c.name, if c.approximate { "~" } else { "" }),
                    None => format!("{}: ?", c.name),
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let state = (tooltip, self.overlay_on);
        if state != self.tray_state {
            tray.update(&state.0, state.1);
            self.tray_state = state;
        }
    }

    fn should_show_overlay(&self) -> bool {
        self.edit.is_some() || (self.overlay_on && !(self.cfg.auto_hide && self.controllers.is_empty()))
    }

    /// Top-left corner for a window of `size` given the saved anchor.
    fn anchored_pos(&self, size: Vec2, monitor: Vec2) -> Pos2 {
        let p = self.cfg.position;
        let x = if p.anchor_right { p.x * monitor.x - size.x } else { p.x * monitor.x };
        let y = if p.anchor_bottom { p.y * monitor.y - size.y } else { p.y * monitor.y };
        pos2(x.clamp(0.0, (monitor.x - size.x).max(0.0)), y.clamp(0.0, (monitor.y - size.y).max(0.0)))
    }

    fn show_settings(&mut self, ctx: &egui::Context) {
        let Some(mut window) = self.settings.take() else { return };
        let builder = egui::ViewportBuilder::default()
            .with_title("Battery Monitor — Settings")
            .with_app_id("battery-monitor-settings")
            .with_inner_size([420.0, 560.0])
            .with_min_inner_size([360.0, 300.0]);
        let mut cfg = self.cfg.clone();
        let action = ctx.show_viewport_immediate(settings_id(), builder, |ui, _class| {
            egui::CentralPanel::default().show(ui, |ui| window.ui(ui, &mut cfg, &self.controllers)).inner
        });
        if cfg.poll_interval_secs != self.cfg.poll_interval_secs {
            self.monitor.set_interval(Duration::from_secs(cfg.poll_interval_secs));
        }
        if cfg.low_threshold != self.cfg.low_threshold {
            self.alerts = Alerts::default();
        }
        self.cfg = cfg;
        match action {
            settings::Action::None => self.settings = Some(window),
            settings::Action::Close => self.save(),
            settings::Action::MoveOverlay => {
                self.save();
                self.start_edit(ctx);
            }
        }
    }

    #[cfg(windows)]
    fn keep_topmost(&mut self, frame: &eframe::Frame) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
        };
        // Games and other topmost windows can push us down; re-assert now and then.
        if self.last_topmost.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.last_topmost = Instant::now();
        if let Ok(handle) = frame.window_handle()
            && let RawWindowHandle::Win32(h) = handle.as_raw()
        {
            let hwnd = HWND(h.hwnd.get() as *mut _);
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }
}

fn settings_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("settings")
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        if let Some(latest) = self.updates.try_iter().last() {
            self.controllers = latest;
            for c in self.alerts.update(&self.controllers, &self.cfg, now) {
                log::info!("{} low: {:?}%", c.name, c.percent);
                if self.cfg.notify_on_low {
                    alerts::notify_low(c);
                }
            }
        }
        self.alerts.tick(now);
        let commands: Vec<Command> = self.commands.try_iter().collect();
        for cmd in commands {
            self.handle(ctx, cmd);
        }
        self.sync_tray();

        // The root viewport must stay mapped while settings are open, since
        // the settings viewport is drawn from its ui pass.
        let visible = self.should_show_overlay() || self.settings.is_some();
        if visible != self.win_visible {
            ctx.send_viewport_cmd(ViewportCommand::Visible(visible));
            self.win_visible = visible;
        }

        if let Some(wait) = self.alerts.next_wakeup(now) {
            ctx.request_repaint_after(wait);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let info = ctx.input(|i| i.viewport().clone());
        let monitor = info.monitor_size.unwrap_or(vec2(1920.0, 1080.0));

        let size = if self.should_show_overlay() {
            let view = overlay::View {
                controllers: &self.controllers,
                cfg: &self.cfg,
                blink_off: self.cfg.blink_on_low && self.alerts.blink_off(now, self.started),
                alerts: &self.alerts,
                editing: self.edit.is_some(),
            };
            let resp = overlay::show(ui, &view);
            let actual = info.outer_rect.map(|r| r.min).or(self.win_pos);
            if let Some(edit) = &mut self.edit {
                // Until the first drag the window follows the saved anchor.
                // While dragging, keep the grabbed point under the pointer:
                // computed from where the window really is, so it self-corrects
                // when the window manager lags behind our move requests.
                if resp.drag_started() {
                    edit.grab = resp.interact_pointer_pos();
                }
                if resp.dragged()
                    && let (Some(grab), Some(pointer), Some(actual)) =
                        (edit.grab, ctx.pointer_latest_pos(), actual)
                {
                    edit.pos = Some(actual + (pointer - grab));
                }
                if resp.drag_stopped() {
                    edit.grab = None;
                }
                if resp.double_clicked() || resp.secondary_clicked() {
                    self.finish_edit(&ctx, monitor);
                }
            }
            overlay::window_size(resp.rect.size())
        } else {
            Vec2::splat(1.0)
        };

        if (size - self.win_size).length() > 0.5 {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            self.win_size = size;
            ctx.request_repaint();
        }
        let pos = match &self.edit {
            Some(Edit { pos: Some(p), .. }) => *p,
            _ => self.anchored_pos(self.win_size, monitor),
        };
        if self.win_pos.is_none_or(|p| (p - pos).length() > 0.5) {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
            self.win_pos = Some(pos);
        }

        self.show_settings(&ctx);

        #[cfg(windows)]
        self.keep_topmost(frame);
        #[cfg(not(windows))]
        let _ = frame;
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save();
    }
}
