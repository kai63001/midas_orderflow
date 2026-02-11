pub mod colors;
pub mod widgets;

use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

use colors::*;

/// Apply the CodeRabbit-style modern retro theme to egui.
pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();

    // Window / panel backgrounds
    visuals.window_fill = BG_ELEVATED;
    visuals.panel_fill = BG_PANEL;
    visuals.extreme_bg_color = BG_BASE;
    visuals.faint_bg_color = BG_ELEVATED;

    // Widgets — non-interactive
    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_SECONDARY);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    // Widgets — inactive (hoverable but not hovered)
    visuals.widgets.inactive.bg_fill = BG_PANEL;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    // Widgets — hovered
    visuals.widgets.hovered.bg_fill = BG_ELEVATED;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, ACCENT_PRIMARY);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_FOCUS);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    // Widgets — active (pressed)
    visuals.widgets.active.bg_fill = ACCENT_PRIMARY_DIM;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_PRIMARY);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    // Widgets — open (menu/popup expanded)
    visuals.widgets.open.bg_fill = BG_ELEVATED;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, ACCENT_PRIMARY);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, ACCENT_PRIMARY);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    // Selection
    visuals.selection.bg_fill = Color32::from_rgba_premultiplied(245, 145, 50, 40);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_PRIMARY);

    // Window
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_shadow = egui::Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(80),
    };

    // Misc
    visuals.resize_corner_size = 8.0;

    ctx.set_visuals(visuals);
}
