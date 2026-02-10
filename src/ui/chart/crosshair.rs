#![allow(dead_code)]

use eframe::egui::{self, FontId, Rect, Stroke};

use crate::theme::colors;

use super::chart_state::ChartState;

/// Render crosshair lines through the current mouse position (or synced from another panel).
///
/// - If the mouse is in this panel: full crosshair with price + time labels.
/// - If the mouse is in another panel but `ChartState.crosshair_pos` is set:
///   synced crosshair lines only (no labels) for ATAS-style cross-panel sync.
pub fn render_crosshair(
    painter: &egui::Painter,
    rect: Rect,
    state: &ChartState,
    mouse_pos: Option<egui::Pos2>,
) {
    // Check if the mouse is physically in this panel.
    let mouse_in_panel = mouse_pos.is_some_and(|p| rect.contains(p));

    if mouse_in_panel {
        // Full crosshair at the actual mouse position.
        let pos = mouse_pos.expect("checked above");
        render_full_crosshair(painter, rect, state, pos);
    } else if let Some((ts, price)) = state.crosshair_pos {
        // Synced crosshair from another panel — just the lines, no labels.
        let x = state.ts_to_x(ts, rect);
        let y = state.price_to_y(price, rect);
        render_synced_crosshair(painter, rect, x, y);
    }
}

/// Full crosshair with labels (when mouse is in this panel).
fn render_full_crosshair(painter: &egui::Painter, rect: Rect, state: &ChartState, pos: egui::Pos2) {
    let stroke = Stroke::new(0.75, colors::CROSSHAIR);
    let label_bg = colors::BG_ELEVATED;
    let label_color = colors::TEXT_PRIMARY;
    let font = FontId::monospace(10.0);

    // Vertical crosshair line.
    painter.line_segment(
        [
            egui::pos2(pos.x, rect.top()),
            egui::pos2(pos.x, rect.bottom()),
        ],
        stroke,
    );

    // Horizontal crosshair line.
    painter.line_segment(
        [
            egui::pos2(rect.left(), pos.y),
            egui::pos2(rect.right(), pos.y),
        ],
        stroke,
    );

    // Price label on the right edge.
    let price = state.y_to_price(pos.y, rect);
    let price_label = format!("{price:.2}");
    let label_pos = egui::pos2(rect.right() - 2.0, pos.y);

    let galley = painter.layout_no_wrap(price_label.clone(), font.clone(), label_color);
    let label_rect = egui::Rect::from_min_size(
        egui::pos2(
            rect.right() - galley.size().x - 6.0,
            pos.y - galley.size().y * 0.5 - 2.0,
        ),
        egui::vec2(galley.size().x + 6.0, galley.size().y + 4.0),
    );
    painter.rect_filled(label_rect, 2.0, label_bg);
    painter.text(
        label_pos,
        egui::Align2::RIGHT_CENTER,
        price_label,
        font.clone(),
        label_color,
    );

    // Time label on the bottom edge.
    let ts = state.x_to_ts(pos.x, rect);
    let time_label = format_crosshair_time(ts);
    let time_pos = egui::pos2(pos.x, rect.bottom() - 2.0);

    let time_galley = painter.layout_no_wrap(time_label.clone(), font.clone(), label_color);
    let time_rect = egui::Rect::from_min_size(
        egui::pos2(
            pos.x - time_galley.size().x * 0.5 - 3.0,
            rect.bottom() - time_galley.size().y - 6.0,
        ),
        egui::vec2(time_galley.size().x + 6.0, time_galley.size().y + 4.0),
    );
    painter.rect_filled(time_rect, 2.0, label_bg);
    painter.text(
        time_pos,
        egui::Align2::CENTER_BOTTOM,
        time_label,
        font,
        label_color,
    );
}

/// Synced crosshair from another panel — just thin lines, no labels.
fn render_synced_crosshair(painter: &egui::Painter, rect: Rect, x: f32, y: f32) {
    let stroke = Stroke::new(0.5, colors::CROSSHAIR);

    // Only draw lines that are within the panel bounds.
    if x > rect.left() && x < rect.right() {
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            stroke,
        );
    }
    if y > rect.top() && y < rect.bottom() {
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            stroke,
        );
    }
}

/// Format a timestamp (ms) into HH:MM:SS for the crosshair label.
fn format_crosshair_time(ts_ms: i64) -> String {
    let total_secs = (ts_ms / 1000) % 86400;
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}
