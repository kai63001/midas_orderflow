#![allow(dead_code)]

use eframe::egui::{self, Rect, Stroke};

use crate::theme::colors;

use super::chart_state::ChartState;

/// Render a cumulative volume delta (CVD) line chart.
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

    // Add a small padding to the value range to avoid the line touching edges.
    let range = (cvd_max - cvd_min).max(0.001);
    let pad = range * 0.05;
    cvd_min -= pad;
    cvd_max += pad;

    // Map CVD values to Y coordinates within the rect.
    let map_y = |val: f64| -> f32 {
        let frac = (val - cvd_min) / (cvd_max - cvd_min);
        rect.bottom() - frac as f32 * rect.height()
    };

    // Draw zero line if the range straddles zero.
    if cvd_min < 0.0 && cvd_max > 0.0 {
        let zero_y = map_y(0.0);
        painter.line_segment(
            [
                egui::pos2(rect.left(), zero_y),
                egui::pos2(rect.right(), zero_y),
            ],
            Stroke::new(0.5, colors::GRID),
        );
    }

    // Build the polyline.
    let points: Vec<egui::Pos2> = visible
        .iter()
        .map(|&(x, val)| egui::pos2(x, map_y(val)))
        .collect();

    painter.add(egui::Shape::line(
        points,
        Stroke::new(1.5, colors::ACCENT_SECONDARY),
    ));
}
