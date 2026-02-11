#![allow(dead_code)]

use eframe::egui::{self, Color32, CornerRadius, Rect, Stroke};

use crate::theme::colors;

use super::chart_state::ChartState;

/// Render a cumulative volume delta (CVD) line chart with fill gradient and zero line.
///
/// `cvd_history` is a slice of `(timestamp_ms, cumulative_delta)` tuples,
/// expected to be sorted by timestamp ascending.
pub fn render_cvd(
    painter: &egui::Painter,
    rect: Rect,
    cvd_history: &[(i64, f64)],
    state: &ChartState,
) {
    if cvd_history.len() < 2 {
        return;
    }

    // Collect visible points and determine Y range.
    let mut visible: Vec<(f32, f64)> = Vec::new();
    let mut cvd_min = f64::MAX;
    let mut cvd_max = f64::MIN;

    for &(ts, val) in cvd_history {
        if ts < state.visible_start_ts || ts > state.visible_end_ts {
            continue;
        }
        let x = state.ts_to_x(ts, rect);
        cvd_min = cvd_min.min(val);
        cvd_max = cvd_max.max(val);
        visible.push((x, val));
    }

    if visible.len() < 2 {
        return;
    }

    let range = (cvd_max - cvd_min).max(0.001);
    let pad = range * 0.05;
    cvd_min -= pad;
    cvd_max += pad;

    let map_y = |val: f64| -> f32 {
        let frac = (val - cvd_min) / (cvd_max - cvd_min);
        rect.bottom() - frac as f32 * rect.height()
    };

    // Zero line (dashed style via segments).
    let has_zero = cvd_min < 0.0 && cvd_max > 0.0;
    let zero_y = if has_zero { map_y(0.0) } else { rect.center().y };

    if has_zero {
        // Draw dashed zero line.
        let dash_len = 6.0;
        let gap_len = 4.0;
        let mut x = rect.left();
        while x < rect.right() {
            let x_end = (x + dash_len).min(rect.right());
            painter.line_segment(
                [egui::pos2(x, zero_y), egui::pos2(x_end, zero_y)],
                Stroke::new(0.7, colors::TEXT_DISABLED),
            );
            x += dash_len + gap_len;
        }

        // Zero label.
        painter.text(
            egui::pos2(rect.left() + 4.0, zero_y - 2.0),
            egui::Align2::LEFT_BOTTOM,
            "0",
            egui::FontId::monospace(colors::FONT_TINY),
            colors::TEXT_DISABLED,
        );
    }

    // Fill gradient under the line.
    let fill_ref_y = if has_zero { zero_y } else { rect.bottom() };

    // Build fill polygon segments (small trapezoids for each pair of points).
    for window in visible.windows(2) {
        let (x1, val1) = window[0];
        let (x2, val2) = window[1];
        let y1 = map_y(val1);
        let y2 = map_y(val2);

        // Choose fill color based on whether above or below zero.
        let avg_val = (val1 + val2) / 2.0;
        let fill_color = if !has_zero || avg_val >= 0.0 {
            Color32::from_rgba_premultiplied(30, 160, 90, 25)
        } else {
            Color32::from_rgba_premultiplied(180, 50, 60, 25)
        };

        let points = vec![
            egui::pos2(x1, y1),
            egui::pos2(x2, y2),
            egui::pos2(x2, fill_ref_y),
            egui::pos2(x1, fill_ref_y),
        ];
        painter.add(egui::Shape::convex_polygon(
            points,
            fill_color,
            Stroke::NONE,
        ));
    }

    // Build the main polyline.
    let points: Vec<egui::Pos2> = visible
        .iter()
        .map(|&(x, val)| egui::pos2(x, map_y(val)))
        .collect();

    painter.add(egui::Shape::line(
        points,
        Stroke::new(2.0, colors::ACCENT_SECONDARY),
    ));

    // Current CVD value badge in top-right corner.
    if let Some(&(_, last_val)) = visible.last() {
        let badge_text = if last_val.abs() >= 1_000_000.0 {
            format!("CVD: {:.1}M", last_val / 1_000_000.0)
        } else if last_val.abs() >= 1000.0 {
            format!("CVD: {:.1}k", last_val / 1000.0)
        } else {
            format!("CVD: {:.1}", last_val)
        };

        let val_color = if last_val >= 0.0 {
            colors::BULLISH
        } else {
            colors::BEARISH
        };

        let font = egui::FontId::monospace(colors::FONT_BODY);
        let galley = painter.layout_no_wrap(badge_text.clone(), font.clone(), val_color);

        let badge_rect = egui::Rect::from_min_size(
            egui::pos2(
                rect.right() - galley.size().x - 14.0,
                rect.top() + 4.0,
            ),
            egui::vec2(galley.size().x + 10.0, galley.size().y + 6.0),
        );

        painter.rect_filled(
            badge_rect,
            CornerRadius::same(4),
            Color32::from_rgba_premultiplied(22, 22, 26, 200),
        );
        painter.text(
            egui::pos2(badge_rect.center().x, badge_rect.center().y),
            egui::Align2::CENTER_CENTER,
            badge_text,
            font,
            val_color,
        );
    }
}
