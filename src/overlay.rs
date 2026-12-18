//! Drawing the overlay content. Window management lives in `app.rs`.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2, pos2, vec2};

use crate::alerts::Alerts;
use crate::config::{Config, DisplayMode, LabelMode, Layout};
use crate::model::{Charge, Controller};

const BASE_FONT: f32 = 15.0;

pub const GREEN: Color32 = Color32::from_rgb(90, 205, 120);
pub const AMBER: Color32 = Color32::from_rgb(240, 185, 50);
pub const RED: Color32 = Color32::from_rgb(240, 75, 65);

pub struct View<'a> {
    pub controllers: &'a [Controller],
    pub cfg: &'a Config,
    /// Hide the low-battery chips in this frame (blink "off" phase).
    pub blink_off: bool,
    /// Which controllers count as low (with hysteresis).
    pub alerts: &'a Alerts,
    /// Draw a placeholder even with no controllers, plus the edit border.
    pub editing: bool,
}

/// Paints the overlay at the top-left of `ui` and returns the area used.
pub fn show(ui: &mut egui::Ui, view: &View) -> egui::Response {
    let cfg = view.cfg;
    let s = cfg.scale;
    let bg = if cfg.show_background || view.editing {
        Color32::from_black_alpha(cfg.background_opacity.max(if view.editing { 200 } else { 0 }))
    } else {
        Color32::TRANSPARENT
    };
    let frame = egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same((6.0 * s) as u8))
        .inner_margin(egui::Margin::symmetric((8.0 * s) as i8, (4.0 * s) as i8))
        .stroke(if view.editing { Stroke::new(2.0, AMBER) } else { Stroke::NONE });

    let resp = frame.show(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.spacing_mut().item_spacing = vec2(5.0 * s, 2.0 * s);
        let body = |ui: &mut egui::Ui| {
            if view.controllers.is_empty() {
                ui.label(RichText::new("🎮 No controller").size(BASE_FONT * s).color(text_color(cfg, None)));
            }
            let many = view.controllers.len() > 1;
            for (i, c) in view.controllers.iter().enumerate() {
                if i > 0 && cfg.layout == Layout::Horizontal {
                    ui.add_space(6.0 * s);
                }
                let hidden = view.blink_off && view.alerts.is_low(&c.key);
                chip(ui, c, i, many, cfg, hidden);
            }
        };
        match cfg.layout {
            Layout::Horizontal => ui.horizontal(body),
            Layout::Vertical => ui.vertical(body),
        };
        if view.editing {
            ui.label(RichText::new("drag · double/right-click to save").size(11.0 * s.max(1.0)).color(AMBER));
        }
    });
    ui.interact(
        resp.response.rect,
        ui.scope_id().with("overlay"),
        if view.editing { Sense::click_and_drag() } else { Sense::hover() },
    )
}

fn chip(ui: &mut egui::Ui, c: &Controller, index: usize, many: bool, cfg: &Config, hidden: bool) {
    let s = cfg.scale;
    let color = text_color(cfg, Some(c));
    let font = BASE_FONT * s;
    ui.horizontal(|ui| {
        // Keep the layout while blinking so the overlay does not jump around.
        if hidden {
            ui.set_invisible();
        }
        let label = match cfg.label {
            LabelMode::None => None,
            LabelMode::Player if many => Some(format!("P{}", index + 1)),
            LabelMode::Player => None,
            LabelMode::Model => Some(c.family.short().to_owned()),
        };
        if let Some(label) = label {
            ui.label(RichText::new(label).size(font * 0.8).color(color.gamma_multiply(0.75)));
        }
        if cfg.display != DisplayMode::Percent {
            let (rect, _) = ui.allocate_exact_size(vec2(26.0, 13.0) * s, Sense::hover());
            battery_icon(ui.painter(), rect, c, color, s);
        } else if matches!(c.charge, Charge::Charging) {
            let (rect, _) = ui.allocate_exact_size(vec2(8.0, 13.0) * s, Sense::hover());
            bolt(ui.painter(), rect, color);
        }
        if cfg.display != DisplayMode::Icon {
            let text = match c.percent {
                Some(p) if c.approximate => format!("~{p}%"),
                Some(p) => format!("{p}%"),
                None => "?".into(),
            };
            ui.label(RichText::new(text).size(font).strong().color(color));
        }
    });
}

pub fn level_color(c: &Controller, threshold: u8) -> Color32 {
    // Plugged in and taking (or done taking) charge: nothing to worry about.
    if matches!(c.charge, Charge::Charging | Charge::Full) {
        return GREEN;
    }
    match c.percent {
        None => Color32::GRAY,
        Some(p) if p <= threshold => RED,
        Some(p) if p <= 50 => AMBER,
        Some(_) => GREEN,
    }
}

fn text_color(cfg: &Config, c: Option<&Controller>) -> Color32 {
    match c {
        Some(c) if cfg.color_by_level => level_color(c, cfg.low_threshold),
        _ => {
            let [r, g, b] = cfg.text_color;
            Color32::from_rgb(r, g, b)
        }
    }
}

fn battery_icon(painter: &egui::Painter, rect: Rect, c: &Controller, color: Color32, s: f32) {
    let nub_w = 2.5 * s;
    let body = Rect::from_min_max(rect.min, pos2(rect.max.x - nub_w, rect.max.y));
    let nub = Rect::from_center_size(
        pos2(rect.max.x - nub_w / 2.0, rect.center().y),
        vec2(nub_w, rect.height() * 0.45),
    );
    painter.rect_stroke(body, 2.0 * s, Stroke::new(1.5 * s, color), egui::StrokeKind::Inside);
    painter.rect_filled(nub, 1.0 * s, color);

    let inner = body.shrink(3.0 * s);
    match c.percent {
        Some(p) => {
            let w = (inner.width() * f32::from(p) / 100.0).max(if p > 0 { 1.5 * s } else { 0.0 });
            painter.rect_filled(Rect::from_min_size(inner.min, vec2(w, inner.height())), 1.0 * s, color);
        }
        None => {
            painter.text(
                body.center(),
                egui::Align2::CENTER_CENTER,
                "?",
                egui::FontId::proportional(body.height() * 0.85),
                color,
            );
        }
    }
    if matches!(c.charge, Charge::Charging) {
        let bolt_rect =
            Rect::from_center_size(body.center(), vec2(body.height() * 0.75, body.height() * 1.05));
        bolt(painter, bolt_rect.expand(1.2 * s), Color32::from_black_alpha(210));
        bolt(painter, bolt_rect, Color32::WHITE);
    }
}

/// A lightning bolt made of two convex triangles.
fn bolt(painter: &egui::Painter, r: Rect, fill: Color32) {
    let p = |x: f32, y: f32| -> Pos2 { pos2(r.min.x + x * r.width(), r.min.y + y * r.height()) };
    let top = vec![p(0.70, 0.0), p(0.10, 0.58), p(0.55, 0.58)];
    let bottom = vec![p(0.45, 0.42), p(0.90, 0.42), p(0.30, 1.0)];
    for tri in [top, bottom] {
        painter.add(egui::Shape::convex_polygon(tri, fill, Stroke::NONE));
    }
}

/// Window size needed for content of `size`; never zero so the window
/// stays valid on every platform.
pub fn window_size(content: Vec2) -> Vec2 {
    vec2(content.x.ceil().max(1.0), content.y.ceil().max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Connection, Family};

    fn pad(percent: u8, charge: Charge) -> Controller {
        Controller {
            key: "k".into(),
            name: "Pad".into(),
            family: Family::DualSense,
            connection: Connection::Wireless,
            percent: Some(percent),
            approximate: false,
            charge,
            source: "test",
        }
    }

    #[test]
    fn charging_is_green_whatever_the_level() {
        assert_eq!(level_color(&pad(15, Charge::Discharging), 20), RED);
        assert_eq!(level_color(&pad(15, Charge::Charging), 20), GREEN);
        assert_eq!(level_color(&pad(45, Charge::Discharging), 20), AMBER);
        assert_eq!(level_color(&pad(100, Charge::Full), 20), GREEN);
    }
}
