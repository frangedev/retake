//! Original Retake palette and studio chrome.

use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};

pub const BG: Color32 = Color32::from_rgb(8, 10, 15);
pub const TEXT: Color32 = Color32::from_rgb(236, 240, 247);
pub const MUTED: Color32 = Color32::from_rgb(143, 152, 170);
pub const LINE: Color32 = Color32::from_rgb(28, 33, 43);
pub const PANEL: Color32 = Color32::from_rgb(14, 17, 24);
pub const TRACK_BG: Color32 = Color32::from_rgb(10, 12, 18);
pub const TRACK: Color32 = Color32::from_rgb(46, 53, 68);
pub const WAVE: Color32 = Color32::from_rgb(138, 154, 194);
pub const FILL: Color32 = Color32::from_rgb(26, 31, 42);
pub const ACCENT: Color32 = Color32::from_rgb(255, 159, 67);
pub const RED: Color32 = Color32::from_rgb(235, 98, 99);

pub const TOP_H: f32 = 48.0;
pub const TRANSPORT_H: f32 = 72.0;
pub const MIXER_W: f32 = 200.0;
pub const SIDE_W: f32 = 360.0;
pub const LOWER_H: f32 = 40.0;
pub const SECTIONS_H: f32 = 24.0;
pub const BARS_H: f32 = 24.0;
pub const MARKS_H: f32 = 28.0;
pub const MIX_H: f32 = 72.0;
pub const LANES_TOP: f32 = SECTIONS_H + BARS_H + MARKS_H + MIX_H;
pub const NAME_W: f32 = 72.0;

pub fn lane_hue(lane: usize) -> Color32 {
    match lane {
        0 => Color32::from_rgb(51, 140, 237),
        1 => Color32::from_rgb(0, 168, 136),
        2 => Color32::from_rgb(152, 135, 239),
        3 => Color32::from_rgb(226, 77, 139),
        4 => Color32::from_rgb(10, 172, 35),
        _ => Color32::from_rgb(138, 144, 160),
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8,
    )
}

pub fn lane_area(lane: usize) -> Color32 {
    mix(BG, lane_hue(lane), 0.20)
}

pub fn lane_floor(lane: usize) -> Color32 {
    mix(BG, lane_hue(lane), 0.06)
}

pub fn lane_head(lane: usize) -> Color32 {
    mix(BG, lane_hue(lane), 0.42)
}

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = BG;
    visuals.faint_bg_color = FILL;
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.inactive.bg_fill = FILL;
    visuals.widgets.hovered.bg_fill = TRACK;
    visuals.widgets.active.bg_fill = TRACK;
    visuals.widgets.open.bg_fill = FILL;
    visuals.selection.bg_fill = mix(BG, TEXT, 0.12);
    visuals.hyperlink_color = ACCENT;
    visuals.window_stroke = Stroke::new(1.0, TRACK);
    ctx.set_visuals(visuals);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(8.0, 4.0);
    });
}

pub fn text_button(ui: &mut egui::Ui, label: &str, on: bool) -> egui::Response {
    let color = if on { TEXT } else { MUTED };
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(13.0).color(color))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .min_size(Vec2::new(24.0, 24.0)),
    )
}

pub fn play_disc(ui: &mut egui::Ui, playing: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
    let painter = ui.painter();
    painter.circle_filled(rect.center(), 20.0, TEXT);
    if playing {
        painter.rect_filled(
            Rect::from_center_size(rect.center() + Vec2::new(-4.0, 0.0), Vec2::new(4.0, 14.0)),
            1.0,
            BG,
        );
        painter.rect_filled(
            Rect::from_center_size(rect.center() + Vec2::new(4.0, 0.0), Vec2::new(4.0, 14.0)),
            1.0,
            BG,
        );
    } else {
        painter.add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(rect.center().x - 5.0, rect.center().y - 8.0),
                Pos2::new(rect.center().x + 8.0, rect.center().y),
                Pos2::new(rect.center().x - 5.0, rect.center().y + 8.0),
            ],
            BG,
            Stroke::NONE,
        ));
    }
    response
}

pub fn record_disc(ui: &mut egui::Ui, recording: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    let painter = ui.painter();
    if recording {
        painter.circle_filled(rect.center(), 16.0, RED);
        painter.rect_filled(
            Rect::from_center_size(rect.center(), Vec2::splat(10.0)),
            2.0,
            BG,
        );
    } else {
        painter.circle_stroke(rect.center(), 15.0, Stroke::new(1.5, RED.gamma_multiply(0.65)));
        painter.circle_filled(rect.center(), 5.0, RED);
    }
    response
}

pub fn mark_button(ui: &mut egui::Ui, held: bool) -> egui::Response {
    let fill = if held {
        ACCENT
    } else {
        mix(PANEL, ACCENT, 0.14)
    };
    let text = if held { BG } else { TEXT };
    ui.add(
        egui::Button::new(egui::RichText::new(if held { "Marking" } else { "Hold to mark" }).size(13.0).color(text))
            .fill(fill)
            .stroke(Stroke::new(1.0, mix(PANEL, ACCENT, 0.6)))
            .corner_radius(18.0)
            .min_size(Vec2::new(112.0, 36.0)),
    )
}

pub fn letter_key(ui: &mut egui::Ui, letter: &str, on: bool) -> egui::Response {
    let fill = if on { TEXT } else { Color32::TRANSPARENT };
    let color = if on { BG } else { MUTED };
    ui.add(
        egui::Button::new(egui::RichText::new(letter).size(12.0).color(color))
            .fill(fill)
            .stroke(if on {
                Stroke::new(1.0, TEXT)
            } else {
                Stroke::NONE
            })
            .corner_radius(4.0)
            .min_size(Vec2::new(24.0, 24.0)),
    )
}

pub fn row_label(ui: &mut egui::Ui, name: &str, height: f32) {
    ui.allocate_ui_with_layout(
        Vec2::new(MIXER_W, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_space(22.0);
            ui.label(egui::RichText::new(name).size(11.0).color(MUTED));
        },
    );
}

pub fn clock_font() -> FontId {
    FontId::proportional(28.0)
}
