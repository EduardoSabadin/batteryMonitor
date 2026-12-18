//! Settings window. Changes apply live; the app saves them when it closes.

use eframe::egui::{self, RichText};

use crate::config::{Config, DisplayMode, LabelMode, Layout};
use crate::model::{Charge, Connection, Controller};
use crate::overlay;

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Close,
    MoveOverlay,
}

pub struct SettingsWindow {
    autostart: Option<auto_launch::AutoLaunch>,
    autostart_on: bool,
    autostart_error: Option<String>,
}

impl SettingsWindow {
    pub fn new() -> Self {
        let autostart = autostart();
        let autostart_on = autostart.as_ref().is_some_and(|a| a.is_enabled().unwrap_or(false));
        Self { autostart, autostart_on, autostart_error: None }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, cfg: &mut Config, controllers: &[Controller]) -> Action {
        let mut action = Action::None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Controllers");
            controllers_table(ui, controllers, cfg.low_threshold);
            ui.add_space(8.0);

            ui.heading("Overlay");
            egui::Grid::new("overlay").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                ui.label("Show");
                egui::ComboBox::from_id_salt("display").selected_text(display_name(cfg.display)).show_ui(
                    ui,
                    |ui| {
                        for m in [DisplayMode::IconAndPercent, DisplayMode::Percent, DisplayMode::Icon] {
                            ui.selectable_value(&mut cfg.display, m, display_name(m));
                        }
                    },
                );
                ui.end_row();

                ui.label("Label");
                egui::ComboBox::from_id_salt("label").selected_text(label_name(cfg.label)).show_ui(
                    ui,
                    |ui| {
                        for m in [LabelMode::Player, LabelMode::Model, LabelMode::None] {
                            ui.selectable_value(&mut cfg.label, m, label_name(m));
                        }
                    },
                );
                ui.end_row();

                ui.label("Layout");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut cfg.layout, Layout::Horizontal, "Horizontal");
                    ui.radio_value(&mut cfg.layout, Layout::Vertical, "Vertical");
                });
                ui.end_row();

                ui.label("Size");
                ui.add(egui::Slider::new(&mut cfg.scale, 0.5..=3.0).step_by(0.05).fixed_decimals(2));
                ui.end_row();

                ui.label("Background");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut cfg.show_background, "");
                    ui.add_enabled(
                        cfg.show_background,
                        egui::Slider::new(&mut cfg.background_opacity, 0..=255).text("opacity"),
                    );
                });
                ui.end_row();

                ui.label("Colors");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut cfg.color_by_level, "By battery level");
                    ui.add_enabled_ui(!cfg.color_by_level, |ui| {
                        ui.color_edit_button_srgb(&mut cfg.text_color)
                    });
                });
                ui.end_row();
            });
            ui.checkbox(&mut cfg.auto_hide, "Hide when no controller is connected");
            if ui.button("Move overlay…").clicked() {
                action = Action::MoveOverlay;
            }
            ui.add_space(8.0);

            ui.heading("Low battery");
            egui::Grid::new("alerts").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                ui.label("Threshold");
                ui.add(egui::Slider::new(&mut cfg.low_threshold, 5..=50).suffix(" %"));
                ui.end_row();
            });
            ui.checkbox(&mut cfg.blink_on_low, "Blink the overlay");
            ui.checkbox(&mut cfg.notify_on_low, "Desktop notification");
            ui.add_space(8.0);

            ui.heading("General");
            egui::Grid::new("general").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                ui.label("Check every");
                ui.add(
                    egui::Slider::new(&mut cfg.poll_interval_secs, Config::MIN_POLL_SECS..=60)
                        .suffix(" s")
                        .logarithmic(true),
                );
                ui.end_row();
            });
            if let Some(auto) = &self.autostart {
                if ui.checkbox(&mut self.autostart_on, "Start with the system").changed() {
                    let result = if self.autostart_on { auto.enable() } else { auto.disable() };
                    self.autostart_error = result.err().map(|e| e.to_string());
                    self.autostart_on = auto.is_enabled().unwrap_or(false);
                }
                if let Some(err) = &self.autostart_error {
                    ui.colored_label(overlay::RED, err);
                }
            }
            if let Some(path) = Config::path() {
                ui.label(RichText::new(format!("Settings file: {}", path.display())).small().weak());
            }
        });

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Reset to defaults").clicked() {
                *cfg = Config { position: cfg.position.clone(), ..Config::default() };
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    action = Action::Close;
                }
            });
        });

        if ui.input(|i| i.viewport().close_requested()) {
            action = Action::Close;
        }
        action
    }
}

fn controllers_table(ui: &mut egui::Ui, controllers: &[Controller], threshold: u8) {
    if controllers.is_empty() {
        ui.label(RichText::new("No controller detected.").weak());
        return;
    }
    egui::Grid::new("controllers").striped(true).num_columns(4).spacing([14.0, 4.0]).show(ui, |ui| {
        for (i, c) in controllers.iter().enumerate() {
            ui.label(format!("P{}", i + 1));
            ui.label(&c.name);
            let level = match c.percent {
                Some(p) if c.approximate => format!("~{p}%"),
                Some(p) => format!("{p}%"),
                None => "?".into(),
            };
            ui.colored_label(overlay::level_color(c, threshold), RichText::new(level).strong());
            let charge = match c.charge {
                Charge::Charging => "charging",
                Charge::Full => "full",
                Charge::Discharging => "on battery",
                Charge::Unknown => "",
            };
            let link = match c.connection {
                Connection::Wired => "USB",
                Connection::Wireless => "wireless",
                Connection::Unknown => "",
            };
            ui.label(RichText::new(format!("{link} {charge}").trim().to_owned()).weak())
                .on_hover_text(format!("source: {}\nid: {}", c.source, c.key));
            ui.end_row();
        }
    });
}

fn display_name(m: DisplayMode) -> &'static str {
    match m {
        DisplayMode::Percent => "Percentage",
        DisplayMode::IconAndPercent => "Icon + percentage",
        DisplayMode::Icon => "Icon",
    }
}

fn label_name(m: LabelMode) -> &'static str {
    match m {
        LabelMode::None => "None",
        LabelMode::Player => "Player number (P1, P2…)",
        LabelMode::Model => "Controller model",
    }
}

fn autostart() -> Option<auto_launch::AutoLaunch> {
    let exe = std::env::current_exe().ok()?;
    auto_launch::AutoLaunchBuilder::new()
        .set_app_name("battery-monitor")
        .set_app_path(&exe.to_string_lossy())
        .build()
        .map_err(|e| log::warn!("autostart unavailable: {e}"))
        .ok()
}
