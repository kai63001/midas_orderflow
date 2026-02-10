#![allow(dead_code)]

use eframe::egui::{self, Color32, FontId, Rect, Stroke, StrokeKind};

use crate::engine::footprint::{FootprintBar, FootprintLevel};
use crate::theme::colors;

use super::chart_state::ChartState;

/// Minimum bar width in pixels before we skip text rendering.
const MIN_BAR_WIDTH_FOR_TEXT: f32 = 50.0;
/// Minimum level height in pixels before we skip text rendering.
const MIN_LEVEL_HEIGHT_FOR_TEXT: f32 = 12.0;
/// Minimum display width for any bar (handles building bars with narrow time spans).
const MIN_BAR_WIDTH_PX: f32 = 40.0;

/// Bullish level fill (green tint — visible on dark bg).
const FILL_BULLISH: Color32 = Color32::from_rgba_premultiplied(30, 115, 65, 155);
/// Bearish level fill (red tint — visible on dark bg).
const FILL_BEARISH: Color32 = Color32::from_rgba_premultiplied(125, 35, 45, 155);
/// Imbalance highlight (orange tint).
const FILL_IMBALANCE: Color32 = Color32::from_rgba_premultiplied(100, 60, 20, 100);
/// Cell border color.
const CELL_BORDER: Color32 = Color32::from_rgba_premultiplied(55, 55, 70, 140);
/// Bar separator color.
const BAR_SEPARATOR: Color32 = Color32::from_rgba_premultiplied(80, 80, 100, 180);

/// Render footprint bars into the given `rect`.
///
/// When `is_dragging` is true, the renderer uses LOD (level-of-detail) mode:
/// only colored blocks are drawn, no text labels. On mouse-up the full bid|ask
/// numbers are rendered at each level.
pub fn render_footprint(
    painter: &egui::Painter,
    rect: Rect,
    footprint_bars: &[FootprintBar],
    state: &ChartState,
    is_dragging: bool,
) {
    if footprint_bars.is_empty() {
        return;
    }

    let duration = state.visible_duration() as f64;
    if duration <= 0.0 {
        return;
    }

    let mut shapes: Vec<egui::Shape> = Vec::with_capacity(footprint_bars.len() * 16);
    let mut text_labels: Vec<(egui::Pos2, egui::Align2, String, FontId, Color32)> = Vec::new();

    for bar in footprint_bars {
        // Skip bars outside the visible window.
        if bar.end_ts < state.visible_start_ts || bar.start_ts > state.visible_end_ts {
            continue;
        }

        let x_left = state.ts_to_x(bar.start_ts, rect);
        let x_right = state.ts_to_x(bar.end_ts, rect);
        let raw_width = x_right - x_left;
        // Ensure minimum visible width (especially for building bars).
        let bar_width = raw_width.max(MIN_BAR_WIDTH_PX);
        // Center the bar if we expanded it.
        let x_start = if raw_width < MIN_BAR_WIDTH_PX {
            let center = (x_left + x_right) * 0.5;
            center - bar_width * 0.5
        } else {
            x_left
        };
        let x_end = x_start + bar_width;
        let x_mid = (x_start + x_end) * 0.5;

        // Find max volume for heat-mapping intensity within this bar.
        let max_vol = bar
            .levels
            .values()
            .map(|l| l.total())
            .fold(0.0_f64, f64::max);

        // Find POC (level with highest total volume).
        let poc_tick = bar
            .levels
            .iter()
            .max_by(|a, b| {
                a.1.total()
                    .partial_cmp(&b.1.total())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(&tick, _)| tick);

        // Bar separator line (left edge).
        shapes.push(egui::Shape::line_segment(
            [
                egui::pos2(x_start, rect.top()),
                egui::pos2(x_start, rect.bottom()),
            ],
            Stroke::new(0.5, BAR_SEPARATOR),
        ));

        for (&tick, level) in &bar.levels {
            let price = tick as f64 * bar.cluster_size;
            let price_top = price + bar.cluster_size * 0.5;
            let price_bot = price - bar.cluster_size * 0.5;

            let y_top = state.price_to_y(price_top, rect);
            let y_bot = state.price_to_y(price_bot, rect);
            let y_min = y_top.min(y_bot);
            let y_max = y_top.max(y_bot);
            let level_height = (y_max - y_min).max(1.0);

            // Skip levels entirely outside the visible area.
            if y_max < rect.top() || y_min > rect.bottom() {
                continue;
            }

            let level_rect =
                Rect::from_min_max(egui::pos2(x_start, y_min), egui::pos2(x_end, y_max));

            // Choose fill color based on delta, with intensity from volume.
            let intensity = if max_vol > 0.0 {
                (level.total() / max_vol).clamp(0.4, 1.0)
            } else {
                0.5
            };

            let base = if level.delta() > 0.0 {
                FILL_BULLISH
            } else {
                FILL_BEARISH
            };
            let fill = scale_alpha(base, intensity as f32);

            // Background block.
            shapes.push(egui::Shape::rect_filled(level_rect, 0.0, fill));

            // Cell border for visual clarity (only when cells are big enough).
            if level_height >= 8.0 {
                shapes.push(egui::Shape::rect_stroke(
                    level_rect,
                    0.0,
                    Stroke::new(0.5, CELL_BORDER),
                    StrokeKind::Inside,
                ));
            }

            // Imbalance highlight: if one side is >= 3x the other, tint orange.
            if is_imbalanced(level, 3.0) {
                shapes.push(egui::Shape::rect_filled(level_rect, 0.0, FILL_IMBALANCE));
            }

            // POC marker.
            if Some(tick) == poc_tick {
                let y_center = y_min + level_height * 0.5;
                shapes.push(egui::Shape::line_segment(
                    [egui::pos2(x_start, y_center), egui::pos2(x_end, y_center)],
                    Stroke::new(1.5, colors::ACCENT_PRIMARY),
                ));
            }

            // Text labels (only when not dragging — LOD).
            if !is_dragging
                && level_height >= MIN_LEVEL_HEIGHT_FOR_TEXT
                && bar_width >= MIN_BAR_WIDTH_FOR_TEXT
            {
                let font = FontId::monospace(9.0);
                let y_center = y_min + level_height * 0.5;

                // Bid label (left half).
                let bid_text = format_vol(level.bid_vol);
                if !bid_text.is_empty() {
                    text_labels.push((
                        egui::pos2(x_mid - 3.0, y_center),
                        egui::Align2::RIGHT_CENTER,
                        bid_text,
                        font.clone(),
                        colors::BEARISH,
                    ));
                }

                // Separator between bid and ask.
                shapes.push(egui::Shape::line_segment(
                    [egui::pos2(x_mid, y_min), egui::pos2(x_mid, y_max)],
                    Stroke::new(0.5, CELL_BORDER),
                ));

                // Ask label (right half).
                let ask_text = format_vol(level.ask_vol);
                if !ask_text.is_empty() {
                    text_labels.push((
                        egui::pos2(x_mid + 3.0, y_center),
                        egui::Align2::LEFT_CENTER,
                        ask_text,
                        font,
                        colors::BULLISH,
                    ));
                }
            }
        }
    }

    // Batch all geometric shapes in one call.
    painter.extend(shapes);

    // Render text labels individually via the painter.
    for (pos, anchor, text, font, color) in text_labels {
        painter.text(pos, anchor, text, font, color);
    }
}

/// Scale the alpha channel of a premultiplied color by `factor` (0.0–1.0).
fn scale_alpha(color: Color32, factor: f32) -> Color32 {
    let [r, g, b, a] = color.to_array();
    Color32::from_rgba_premultiplied(
        (r as f32 * factor) as u8,
        (g as f32 * factor) as u8,
        (b as f32 * factor) as u8,
        (a as f32 * factor.max(0.3)) as u8,
    )
}

/// Check if a level is imbalanced (one side dominates by `ratio`).
fn is_imbalanced(level: &FootprintLevel, ratio: f64) -> bool {
    if level.bid_vol > 0.0 && level.ask_vol / level.bid_vol >= ratio {
        return true;
    }
    if level.ask_vol > 0.0 && level.bid_vol / level.ask_vol >= ratio {
        return true;
    }
    false
}

/// Format volume for display (compact form).
fn format_vol(vol: f64) -> String {
    if vol >= 1000.0 {
        format!("{:.1}k", vol / 1000.0)
    } else if vol >= 1.0 {
        format!("{:.1}", vol)
    } else if vol > 0.0 {
        format!("{:.3}", vol)
    } else {
        String::new()
    }
}
