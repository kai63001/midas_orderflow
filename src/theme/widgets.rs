#![allow(dead_code)]

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, StrokeKind};

use super::colors;

/// Render a section header: orange monospace label with a subtle bottom border.
pub fn section_header(ui: &mut egui::Ui, label: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .monospace()
                .size(colors::FONT_HEADER)
                .color(colors::ACCENT_PRIMARY)
                .strong(),
        );
    });
    let rect = ui.available_rect_before_wrap();
    let y = ui.cursor().top();
    ui.painter().line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(0.5, colors::BORDER_LIGHT),
    );
    ui.add_space(2.0);
}

/// Render a pill-shaped badge with a colored dot and label text.
/// Returns the response for click detection.
pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.painter().layout_no_wrap(
            format!("  {text}  "),
            egui::FontId::monospace(colors::FONT_SMALL),
            colors::TEXT_PRIMARY,
        ).size().x + 16.0, 20.0),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    // Pill background
    painter.rect_filled(rect, CornerRadius::same(10), colors::BG_ELEVATED);
    painter.rect_stroke(rect, CornerRadius::same(10), Stroke::new(0.5, colors::BORDER), StrokeKind::Outside);
    // Colored dot
    let dot_center = egui::pos2(rect.left() + 10.0, rect.center().y);
    painter.circle_filled(dot_center, 3.0, color);
    // Label text
    painter.text(
        egui::pos2(rect.left() + 18.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::monospace(colors::FONT_SMALL),
        colors::TEXT_PRIMARY,
    );
    response
}

/// Render a stat row: label on left (secondary), value on right (colored).
pub fn stat_row(ui: &mut egui::Ui, label: &str, value: &str, value_color: Color32) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .monospace()
                .size(colors::FONT_SMALL)
                .color(colors::TEXT_SECONDARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .monospace()
                    .size(colors::FONT_BODY)
                    .color(value_color)
                    .strong(),
            );
        });
    });
}

/// Standard panel frame with CodeRabbit-style rounded corners (8px) and padding.
pub fn panel_frame() -> Frame {
    Frame {
        inner_margin: Margin::same(colors::PANEL_PADDING),
        outer_margin: Margin::same(0.0),
        corner_radius: CornerRadius::same(8),
        shadow: egui::Shadow::NONE,
        fill: colors::BG_PANEL,
        stroke: Stroke::new(1.0, colors::BORDER),
    }
}

/// Card frame with optional accent side-stripe.
pub fn card_frame(accent: Color32) -> Frame {
    Frame {
        inner_margin: Margin::same(6.0),
        outer_margin: Margin::same(2.0),
        corner_radius: CornerRadius::same(6),
        shadow: egui::Shadow::NONE,
        fill: colors::BG_ELEVATED,
        stroke: Stroke::new(1.0, accent.gamma_multiply(0.4)),
    }
}

/// Pill-shaped toggle button. Returns true if clicked.
pub fn pill_toggle(ui: &mut egui::Ui, label: &str, is_active: bool) -> bool {
    let text = RichText::new(label).monospace().size(colors::FONT_SMALL);
    let btn = if is_active {
        egui::Button::new(text.color(colors::BG_BASE).strong())
            .fill(colors::ACCENT_PRIMARY)
            .corner_radius(CornerRadius::same(12))
    } else {
        egui::Button::new(text.color(colors::TEXT_SECONDARY))
            .fill(colors::BG_ELEVATED)
            .stroke(Stroke::new(0.5, colors::BORDER))
            .corner_radius(CornerRadius::same(12))
    };
    ui.add(btn).clicked()
}

/// Render a horizontal progress/score bar with color gradient.
pub fn score_bar(ui: &mut egui::Ui, score: f32, max_score: f32, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter();

    // Background
    painter.rect_filled(rect, (height / 2.0), colors::BG_BASE);

    // Filled portion
    let ratio = (score / max_score).clamp(0.0, 1.0);
    let fill_color = score_color(score, max_score);
    let fill_rect = egui::Rect::from_min_size(
        rect.min,
        egui::vec2(rect.width() * ratio, rect.height()),
    );
    painter.rect_filled(fill_rect, (height / 2.0), fill_color);
}

/// Score-based color: red (0) → orange (50) → green (100).
pub fn score_color(score: f32, max: f32) -> Color32 {
    let t = (score / max).clamp(0.0, 1.0);
    if t < 0.5 {
        // Red to orange
        let f = t * 2.0;
        Color32::from_rgb(
            (220.0 + 25.0 * f) as u8,
            (65.0 + 80.0 * f) as u8,
            (65.0 - 15.0 * f) as u8,
        )
    } else {
        // Orange to green
        let f = (t - 0.5) * 2.0;
        Color32::from_rgb(
            (245.0 - 195.0 * f) as u8,
            (145.0 + 50.0 * f) as u8,
            (50.0 + 70.0 * f) as u8,
        )
    }
}

/// Segmented control (pill group). Returns the index of the selected item.
pub fn segmented_control(
    ui: &mut egui::Ui,
    labels: &[&str],
    selected: usize,
) -> usize {
    let mut new_selected = selected;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, label) in labels.iter().enumerate() {
            let is_active = i == selected;
            let text = RichText::new(*label)
                .monospace()
                .size(colors::FONT_SMALL);

            let (fill, text_color) = if is_active {
                (colors::ACCENT_PRIMARY, colors::BG_BASE)
            } else {
                (colors::BG_ELEVATED, colors::TEXT_SECONDARY)
            };

            let corner = if i == 0 {
                CornerRadius { nw: 10, sw: 10, ne: 0, se: 0 }
            } else if i == labels.len() - 1 {
                CornerRadius { nw: 0, sw: 0, ne: 10, se: 10 }
            } else {
                CornerRadius::ZERO
            };

            let btn = egui::Button::new(text.color(text_color))
                .fill(fill)
                .corner_radius(corner)
                .stroke(Stroke::new(0.5, colors::BORDER));
            if ui.add(btn).clicked() {
                new_selected = i;
            }
        }
    });
    new_selected
}
