#![allow(dead_code)]

use eframe::egui::{self, Color32, Rect, Stroke};

use crate::theme::colors;
use crate::types::Bar;

use super::chart_state::ChartState;

/// Render candlestick bars into the given `rect` using the provided `painter`.
///
/// Only bars overlapping the visible time window are processed. Shapes are
/// batched into a single `painter.extend()` call for efficiency.
pub fn render_candles(painter: &egui::Painter, rect: Rect, bars: &[Bar], state: &ChartState) {
    if bars.is_empty() {
        return;
    }

    let duration = state.visible_duration() as f64;
    if duration <= 0.0 {
        return;
    }

    let mut shapes: Vec<egui::Shape> = Vec::with_capacity(bars.len() * 2);

    // Compute a sensible body width from the average bar duration.
    let bar_width_px = compute_body_width(bars, state, rect);

    for bar in bars {
        // Skip bars entirely outside the viewport.
        if bar.end_ts < state.visible_start_ts || bar.start_ts > state.visible_end_ts {
            continue;
        }

        let mid_ts = (bar.start_ts + bar.end_ts) / 2;
        let cx = state.ts_to_x(mid_ts, rect);
        let half_w = bar_width_px * 0.5;

        let color = candle_color(bar.ohlc.is_bullish());

        let open_y = state.price_to_y(bar.ohlc.open, rect);
        let close_y = state.price_to_y(bar.ohlc.close, rect);
        let high_y = state.price_to_y(bar.ohlc.high, rect);
        let low_y = state.price_to_y(bar.ohlc.low, rect);

        // Wick (high to low) as a vertical line.
        shapes.push(egui::Shape::line_segment(
            [egui::pos2(cx, high_y), egui::pos2(cx, low_y)],
            Stroke::new(1.0, color),
        ));

        // Body (open to close) as a filled rect.
        let body_top = open_y.min(close_y);
        let body_bot = open_y.max(close_y);
        // Ensure at least 1px body for doji candles.
        let body_bot = if (body_bot - body_top) < 1.0 {
            body_top + 1.0
        } else {
            body_bot
        };

        let body_rect = Rect::from_min_max(
            egui::pos2(cx - half_w, body_top),
            egui::pos2(cx + half_w, body_bot),
        );

        shapes.push(egui::Shape::rect_filled(body_rect, 0.0, color));
    }

    painter.extend(shapes);
}

/// Choose bullish/bearish color.
fn candle_color(bullish: bool) -> Color32 {
    if bullish {
        colors::BULLISH
    } else {
        colors::BEARISH
    }
}

/// Compute a reasonable body width in pixels based on bar period and zoom level.
fn compute_body_width(bars: &[Bar], state: &ChartState, rect: Rect) -> f32 {
    // Estimate bar period from the first two bars, or use a fallback.
    let period_ms = if bars.len() >= 2 {
        (bars[1].start_ts - bars[0].start_ts).max(1)
    } else {
        300_000 // 5 min default
    };

    let duration = state.visible_duration() as f64;
    if duration <= 0.0 {
        return 4.0;
    }

    let px_per_ms = rect.width() as f64 / duration;
    let raw = (period_ms as f64 * px_per_ms * 0.75) as f32;

    // Clamp to a sensible range.
    raw.clamp(2.0, 40.0)
}
