#![allow(dead_code)]

use eframe::egui::{self, FontId, Rect, Stroke};

use crate::theme::colors;

use super::chart_state::ChartState;

/// Render chart overlays: VWAP line, key price levels, and signal markers.
///
/// `levels` is a slice of `(price, label)` pairs for key horizontal levels
/// (e.g. PDH, PDL, POC, VAH, VAL).
pub fn render_overlays(
    painter: &egui::Painter,
    rect: Rect,
    state: &ChartState,
    vwap: f64,
    levels: &[(f64, &str)],
) {
    // --- VWAP line ---
    let vwap_y = state.price_to_y(vwap, rect);
    if vwap_y > rect.top() && vwap_y < rect.bottom() {
        painter.line_segment(
            [
                egui::pos2(rect.left(), vwap_y),
                egui::pos2(rect.right(), vwap_y),
            ],
            Stroke::new(1.0, colors::VWAP),
        );

        let font = FontId::monospace(9.0);
        painter.text(
            egui::pos2(rect.left() + 4.0, vwap_y - 2.0),
            egui::Align2::LEFT_BOTTOM,
            format!("VWAP {vwap:.2}"),
            font,
            colors::VWAP,
        );
    }

    // --- Key levels ---
    render_key_levels(painter, rect, state, levels);
}

/// Draw horizontal lines at key price levels with labels.
fn render_key_levels(
    painter: &egui::Painter,
    rect: Rect,
    state: &ChartState,
    levels: &[(f64, &str)],
) {
    let font = FontId::monospace(9.0);
    let stroke = Stroke::new(1.0, colors::ACCENT_PRIMARY_DIM);

    for &(price, label) in levels {
        let y = state.price_to_y(price, rect);
        if y <= rect.top() || y >= rect.bottom() {
            continue;
        }

        // Dashed-feel: use a slightly more transparent stroke.
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            stroke,
        );

        // Label on the left side.
        let text = format!("{label} {price:.2}");
        painter.text(
            egui::pos2(rect.left() + 4.0, y - 2.0),
            egui::Align2::LEFT_BOTTOM,
            text,
            font.clone(),
            colors::ACCENT_PRIMARY_DIM,
        );
    }
}

/// Render a horizontal last-traded-price line with a price badge on the right edge.
pub fn render_last_price(painter: &egui::Painter, rect: Rect, state: &ChartState, last_price: f64) {
    let y = state.price_to_y(last_price, rect);
    if y <= rect.top() || y >= rect.bottom() {
        return;
    }

    let color = colors::LAST_PRICE;

    // Draw dashed horizontal line (segments with gaps).
    let dash_len = 6.0_f32;
    let gap_len = 4.0_f32;
    let stroke = Stroke::new(1.0, color);
    let badge_width = 70.0_f32;
    let line_end = rect.right() - badge_width;
    let mut x = rect.left();
    while x < line_end {
        let seg_end = (x + dash_len).min(line_end);
        painter.line_segment([egui::pos2(x, y), egui::pos2(seg_end, y)], stroke);
        x += dash_len + gap_len;
    }

    // Draw price badge on the right edge.
    let font = FontId::monospace(10.0);
    let text = format!("{last_price:.2}");
    let badge_rect = Rect::from_min_size(
        egui::pos2(rect.right() - badge_width, y - 9.0),
        egui::vec2(badge_width, 18.0),
    );
    painter.rect_filled(badge_rect, 2.0, color);
    painter.text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        colors::BG_BASE,
    );
}

/// Render signal markers at specific timestamps on the chart.
///
/// Each marker is a small colored triangle/diamond above or below the bar.
/// `signals` is a slice of `(timestamp_ms, price, is_bullish)`.
pub fn render_signal_markers(
    painter: &egui::Painter,
    rect: Rect,
    state: &ChartState,
    signals: &[(i64, f64, bool)],
) {
    let marker_size = 6.0_f32;

    for &(ts, price, is_bullish) in signals {
        if ts < state.visible_start_ts || ts > state.visible_end_ts {
            continue;
        }

        let x = state.ts_to_x(ts, rect);
        let y = state.price_to_y(price, rect);

        let color = if is_bullish {
            colors::BULLISH
        } else {
            colors::BEARISH
        };

        // Draw a small diamond shape.
        let points = if is_bullish {
            // Arrow up below the bar.
            vec![
                egui::pos2(x, y + marker_size),
                egui::pos2(x - marker_size * 0.5, y + marker_size * 2.0),
                egui::pos2(x + marker_size * 0.5, y + marker_size * 2.0),
            ]
        } else {
            // Arrow down above the bar.
            vec![
                egui::pos2(x, y - marker_size),
                egui::pos2(x - marker_size * 0.5, y - marker_size * 2.0),
                egui::pos2(x + marker_size * 0.5, y - marker_size * 2.0),
            ]
        };

        painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
    }
}
