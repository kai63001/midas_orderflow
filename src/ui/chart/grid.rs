#![allow(dead_code)]

use eframe::egui::{self, FontId, Rect, Stroke};

use crate::theme::colors;

use super::chart_state::ChartState;

/// Render subtle grid lines (horizontal for price, vertical for time).
pub fn render_grid(painter: &egui::Painter, rect: Rect, state: &ChartState) {
    let stroke = Stroke::new(0.5, colors::GRID);
    let label_color = colors::TEXT_DISABLED;
    let font = FontId::monospace(9.0);

    // --- Horizontal (price) grid lines ---
    let price_step = nice_price_step(state.price_high - state.price_low, rect.height());
    if price_step > 0.0 {
        // Start at the first tick-aligned price above price_low.
        let first = (state.price_low / price_step).ceil() * price_step;
        let mut price = first;
        while price < state.price_high {
            let y = state.price_to_y(price, rect);
            if y > rect.top() && y < rect.bottom() {
                painter.line_segment(
                    [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                    stroke,
                );
            }
            price += price_step;
        }
    }

    // --- Vertical (time) grid lines ---
    let time_step_ms = nice_time_step(state.visible_duration(), rect.width());
    if time_step_ms > 0 {
        let first_ts = ((state.visible_start_ts / time_step_ms) + 1) * time_step_ms;
        let mut ts = first_ts;
        while ts < state.visible_end_ts {
            let x = state.ts_to_x(ts, rect);
            if x > rect.left() && x < rect.right() {
                painter.line_segment(
                    [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                    stroke,
                );
                // Time label at the bottom edge.
                painter.text(
                    egui::pos2(x, rect.bottom() - 2.0),
                    egui::Align2::CENTER_BOTTOM,
                    format_time_label(ts),
                    font.clone(),
                    label_color,
                );
            }
            ts += time_step_ms;
        }
    }
}

/// Choose a "nice" price step so that roughly 5-10 lines appear on screen.
fn nice_price_step(price_range: f64, height_px: f32) -> f64 {
    if price_range <= 0.0 || height_px <= 0.0 {
        return 0.0;
    }
    // Target about 6 grid lines.
    let raw = price_range / 6.0;
    nice_round(raw)
}

/// Choose a "nice" time step in ms so that roughly 5-8 labels appear.
fn nice_time_step(duration_ms: i64, width_px: f32) -> i64 {
    if duration_ms <= 0 || width_px <= 0.0 {
        return 0;
    }
    // Target about 6 grid lines.
    let raw_ms = duration_ms as f64 / 6.0;

    // Snap to common intervals (in ms).
    let candidates = [
        1_000,      // 1s
        5_000,      // 5s
        15_000,     // 15s
        30_000,     // 30s
        60_000,     // 1m
        300_000,    // 5m
        900_000,    // 15m
        1_800_000,  // 30m
        3_600_000,  // 1h
        14_400_000, // 4h
        86_400_000, // 1d
    ];

    for &c in &candidates {
        if c as f64 >= raw_ms * 0.6 {
            return c;
        }
    }
    // Fallback: 1 day.
    86_400_000
}

/// Round a value to a "nice" number (1, 2, 5 series).
fn nice_round(val: f64) -> f64 {
    if val <= 0.0 {
        return 0.0;
    }
    let exp = val.log10().floor();
    let base = 10.0_f64.powf(exp);
    let frac = val / base;

    let nice = if frac <= 1.5 {
        1.0
    } else if frac <= 3.5 {
        2.0
    } else if frac <= 7.5 {
        5.0
    } else {
        10.0
    };

    nice * base
}

/// Format a price for the grid label.
fn format_price(price: f64) -> String {
    if price.abs() >= 1000.0 {
        format!("{:.1}", price)
    } else if price.abs() >= 1.0 {
        format!("{:.2}", price)
    } else {
        format!("{:.4}", price)
    }
}

/// Format a timestamp (ms) into a short time label (HH:MM or HH:MM:SS).
fn format_time_label(ts_ms: i64) -> String {
    // Simple modular time-of-day formatting (UTC).
    let total_secs = (ts_ms / 1000) % 86400;
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;

    if s == 0 {
        format!("{h:02}:{m:02}")
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}
