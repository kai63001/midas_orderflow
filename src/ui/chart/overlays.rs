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

/// Render trade plan levels on the chart: entry zone, SL, TP1/TP2.
pub fn render_plan_levels(
    painter: &egui::Painter,
    rect: Rect,
    state: &ChartState,
    plan: &crate::planner::suggestions::TradePlan,
) {
    let font = FontId::monospace(9.0);

    // Entry zone (semi-transparent rectangle between ideal and worst).
    let entry_y_ideal = state.price_to_y(plan.entry_zone.ideal, rect);
    let entry_y_worst = state.price_to_y(plan.entry_zone.worst, rect);
    let entry_top = entry_y_ideal.min(entry_y_worst);
    let entry_bottom = entry_y_ideal.max(entry_y_worst);

    if entry_bottom > rect.top() && entry_top < rect.bottom() {
        let entry_rect = Rect::from_min_max(
            egui::pos2(rect.left(), entry_top.max(rect.top())),
            egui::pos2(rect.right(), entry_bottom.min(rect.bottom())),
        );
        painter.rect_filled(
            entry_rect,
            0.0,
            egui::Color32::from_rgba_unmultiplied(240, 140, 20, 20),
        );
        painter.text(
            egui::pos2(rect.left() + 4.0, entry_top.max(rect.top()) + 2.0),
            egui::Align2::LEFT_TOP,
            format!(
                "ENTRY {:.2}–{:.2}",
                plan.entry_zone.ideal, plan.entry_zone.worst
            ),
            font.clone(),
            colors::ACCENT_PRIMARY,
        );
    }

    // Stop loss (red dashed line).
    let sl_y = state.price_to_y(plan.stop_loss.price, rect);
    if sl_y > rect.top() && sl_y < rect.bottom() {
        let dash_len = 6.0_f32;
        let gap_len = 4.0_f32;
        let stroke = Stroke::new(1.5, colors::BEARISH);
        let mut x = rect.left();
        while x < rect.right() {
            let seg_end = (x + dash_len).min(rect.right());
            painter.line_segment([egui::pos2(x, sl_y), egui::pos2(seg_end, sl_y)], stroke);
            x += dash_len + gap_len;
        }
        painter.text(
            egui::pos2(rect.left() + 4.0, sl_y - 2.0),
            egui::Align2::LEFT_BOTTOM,
            format!("SL {:.2}", plan.stop_loss.price),
            font.clone(),
            colors::BEARISH,
        );
    }

    // TP1 (green line).
    let tp1_y = state.price_to_y(plan.take_profit_1, rect);
    if tp1_y > rect.top() && tp1_y < rect.bottom() {
        painter.line_segment(
            [
                egui::pos2(rect.left(), tp1_y),
                egui::pos2(rect.right(), tp1_y),
            ],
            Stroke::new(1.0, colors::BULLISH),
        );
        painter.text(
            egui::pos2(rect.left() + 4.0, tp1_y - 2.0),
            egui::Align2::LEFT_BOTTOM,
            format!("TP1 {:.2}", plan.take_profit_1),
            font.clone(),
            colors::BULLISH,
        );
    }

    // TP2 (green dashed line).
    if let Some(tp2) = plan.take_profit_2 {
        let tp2_y = state.price_to_y(tp2, rect);
        if tp2_y > rect.top() && tp2_y < rect.bottom() {
            let dash_len = 6.0_f32;
            let gap_len = 4.0_f32;
            let stroke = Stroke::new(1.0, colors::BULLISH);
            let mut x = rect.left();
            while x < rect.right() {
                let seg_end = (x + dash_len).min(rect.right());
                painter.line_segment([egui::pos2(x, tp2_y), egui::pos2(seg_end, tp2_y)], stroke);
                x += dash_len + gap_len;
            }
            painter.text(
                egui::pos2(rect.left() + 4.0, tp2_y - 2.0),
                egui::Align2::LEFT_BOTTOM,
                format!("TP2 {:.2}", tp2),
                font,
                colors::BULLISH,
            );
        }
    }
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
