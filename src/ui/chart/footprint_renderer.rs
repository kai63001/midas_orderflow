#![allow(dead_code)]

use eframe::egui::{self, Color32, FontId, Rect, Stroke, StrokeKind};
use std::collections::BTreeMap;

use crate::engine::footprint::{FootprintBar, FootprintLevel};
use crate::theme::colors;

use super::chart_state::ChartState;

/// Minimum bar width in pixels before we skip text rendering.
const MIN_BAR_WIDTH_FOR_TEXT: f32 = 40.0;
/// Minimum level height in pixels before we skip text rendering.
const MIN_LEVEL_HEIGHT_FOR_TEXT: f32 = 10.0;
/// Minimum display width for any bar (handles building bars with narrow time spans).
const MIN_BAR_WIDTH_PX: f32 = 36.0;
/// Width of the delta summary bar on the right edge of each bar.
const DELTA_BAR_WIDTH: f32 = 6.0;
/// Minimum stacked imbalance run length.
const STACKED_IMBALANCE_MIN: usize = 3;

/// Bullish level fill (green tint).
const FILL_BULLISH: Color32 = Color32::from_rgba_premultiplied(25, 120, 60, 160);
/// Bearish level fill (red tint).
const FILL_BEARISH: Color32 = Color32::from_rgba_premultiplied(130, 30, 45, 160);
/// Imbalance highlight (bright orange tint).
const FILL_IMBALANCE: Color32 = Color32::from_rgba_premultiplied(180, 100, 30, 70);
/// Cell border color.
const CELL_BORDER: Color32 = Color32::from_rgba_premultiplied(50, 50, 65, 140);
/// Bar separator color.
const BAR_SEPARATOR: Color32 = Color32::from_rgba_premultiplied(70, 70, 90, 180);
/// Value area fill.
const VALUE_AREA_FILL: Color32 = Color32::from_rgba_premultiplied(245, 145, 50, 12);
/// Value area border.
const VALUE_AREA_BORDER: Color32 = Color32::from_rgba_premultiplied(245, 145, 50, 50);
/// POC glow (behind the main line).
const POC_GLOW: Color32 = Color32::from_rgba_premultiplied(245, 145, 50, 35);

/// Footprint rendering options.
pub struct FootprintRenderOptions {
    pub imbalance_ratio: f64,
    pub show_poc: bool,
    pub show_value_area: bool,
    pub show_delta_bar: bool,
}

impl Default for FootprintRenderOptions {
    fn default() -> Self {
        Self {
            imbalance_ratio: 3.0,
            show_poc: true,
            show_value_area: true,
            show_delta_bar: true,
        }
    }
}

/// Render footprint bars into the given `rect`.
///
/// When `is_dragging` is true, the renderer uses LOD mode:
/// only colored blocks are drawn, no text labels.
pub fn render_footprint(
    painter: &egui::Painter,
    rect: Rect,
    footprint_bars: &[FootprintBar],
    state: &ChartState,
    is_dragging: bool,
    options: &FootprintRenderOptions,
) {
    if footprint_bars.is_empty() {
        return;
    }

    let duration = state.visible_duration() as f64;
    if duration <= 0.0 {
        return;
    }

    let mut shapes: Vec<egui::Shape> = Vec::with_capacity(footprint_bars.len() * 24);
    let mut text_labels: Vec<(egui::Pos2, egui::Align2, String, FontId, Color32)> = Vec::new();

    for bar in footprint_bars {
        // Skip bars outside the visible window.
        if bar.end_ts < state.visible_start_ts || bar.start_ts > state.visible_end_ts {
            continue;
        }

        // Skip empty bars.
        if bar.levels.is_empty() {
            continue;
        }

        let x_left = state.ts_to_x(bar.start_ts, rect);
        let x_right = state.ts_to_x(bar.end_ts, rect);
        let raw_width = x_right - x_left;
        let bar_width = raw_width.max(MIN_BAR_WIDTH_PX);
        let x_start = if raw_width < MIN_BAR_WIDTH_PX {
            let center = (x_left + x_right) * 0.5;
            center - bar_width * 0.5
        } else {
            x_left
        };
        let x_end = x_start + bar_width;

        // Delta bar region on right edge.
        let content_x_end = if options.show_delta_bar {
            x_end - DELTA_BAR_WIDTH - 1.0
        } else {
            x_end
        };
        let content_mid = (x_start + content_x_end) * 0.5;

        // Max volume for intensity mapping.
        let max_vol = bar
            .levels
            .values()
            .map(|l| l.total())
            .fold(0.0_f64, f64::max);

        // POC tick.
        let poc_tick = bar
            .levels
            .iter()
            .max_by(|a, b| {
                a.1.total()
                    .partial_cmp(&b.1.total())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(&tick, _)| tick);

        // Value area.
        let value_area = if options.show_value_area {
            compute_value_area(&bar.levels, 0.70)
        } else {
            None
        };

        // Stacked imbalances.
        let stacked = bar.stacked_imbalances(options.imbalance_ratio, STACKED_IMBALANCE_MIN);

        // Bar separator.
        shapes.push(egui::Shape::line_segment(
            [
                egui::pos2(x_start, rect.top()),
                egui::pos2(x_start, rect.bottom()),
            ],
            Stroke::new(0.5, BAR_SEPARATOR),
        ));

        // --- Value Area background ---
        if let Some((va_low_tick, va_high_tick)) = value_area {
            let va_top_price = (va_high_tick as f64 + 0.5) * bar.cluster_size;
            let va_bot_price = (va_low_tick as f64 - 0.5) * bar.cluster_size;
            let va_y_top = state.price_to_y(va_top_price, rect);
            let va_y_bot = state.price_to_y(va_bot_price, rect);
            let va_rect = Rect::from_min_max(
                egui::pos2(x_start, va_y_top.min(va_y_bot)),
                egui::pos2(content_x_end, va_y_top.max(va_y_bot)),
            );
            shapes.push(egui::Shape::rect_filled(va_rect, 0.0, VALUE_AREA_FILL));
            shapes.push(egui::Shape::rect_stroke(
                va_rect,
                0.0,
                Stroke::new(0.5, VALUE_AREA_BORDER),
                StrokeKind::Inside,
            ));
        }

        // --- Per-level rendering ---
        for (&tick, level) in &bar.levels {
            let price = tick as f64 * bar.cluster_size;
            let price_top = price + bar.cluster_size * 0.5;
            let price_bot = price - bar.cluster_size * 0.5;

            let y_top = state.price_to_y(price_top, rect);
            let y_bot = state.price_to_y(price_bot, rect);
            let y_min = y_top.min(y_bot);
            let y_max = y_top.max(y_bot);
            let level_height = (y_max - y_min).max(1.0);

            if y_max < rect.top() || y_min > rect.bottom() {
                continue;
            }
            if y_min.is_nan() || y_max.is_nan() {
                continue;
            }

            let level_rect = Rect::from_min_max(
                egui::pos2(x_start, y_min),
                egui::pos2(content_x_end, y_max),
            );

            // Volume-based intensity.
            let intensity = if max_vol > 0.0 {
                (level.total() / max_vol).clamp(0.3, 1.0)
            } else {
                0.4
            };

            // Gradient: blend between bullish/bearish based on delta proportion.
            let total = level.total();
            let delta_ratio = if total > 0.0 {
                ((level.ask_vol - level.bid_vol) / total).clamp(-1.0, 1.0)
            } else {
                0.0
            };

            let fill = blend_delta_color(delta_ratio, intensity as f32);
            shapes.push(egui::Shape::rect_filled(level_rect, 0.0, fill));

            // Cell border.
            if level_height >= 6.0 {
                shapes.push(egui::Shape::rect_stroke(
                    level_rect,
                    0.0,
                    Stroke::new(0.5, CELL_BORDER),
                    StrokeKind::Inside,
                ));
            }

            // Imbalance highlight.
            if is_imbalanced(level, options.imbalance_ratio) {
                shapes.push(egui::Shape::rect_filled(level_rect, 0.0, FILL_IMBALANCE));
            }

            // POC marker with glow.
            if options.show_poc && Some(tick) == poc_tick {
                let y_center = y_min + level_height * 0.5;
                shapes.push(egui::Shape::line_segment(
                    [
                        egui::pos2(x_start, y_center),
                        egui::pos2(content_x_end, y_center),
                    ],
                    Stroke::new(5.0, POC_GLOW),
                ));
                shapes.push(egui::Shape::line_segment(
                    [
                        egui::pos2(x_start, y_center),
                        egui::pos2(content_x_end, y_center),
                    ],
                    Stroke::new(2.0, colors::ACCENT_PRIMARY),
                ));
            }

            // Text labels (LOD: skip during drag).
            if !is_dragging
                && level_height >= MIN_LEVEL_HEIGHT_FOR_TEXT
                && bar_width >= MIN_BAR_WIDTH_FOR_TEXT
            {
                let font_size = (level_height * 0.6).clamp(7.0, 11.0);
                let font = FontId::monospace(font_size);
                let y_center = y_min + level_height * 0.5;
                let pad = (bar_width * 0.015).max(2.0).min(8.0);

                // Bid label (left half).
                let bid_text = format_vol(level.bid_vol);
                if !bid_text.is_empty() {
                    text_labels.push((
                        egui::pos2(content_mid - pad, y_center),
                        egui::Align2::RIGHT_CENTER,
                        bid_text,
                        font.clone(),
                        colors::BEARISH,
                    ));
                }

                // Separator.
                shapes.push(egui::Shape::line_segment(
                    [
                        egui::pos2(content_mid, y_min),
                        egui::pos2(content_mid, y_max),
                    ],
                    Stroke::new(0.5, CELL_BORDER),
                ));

                // Ask label (right half).
                let ask_text = format_vol(level.ask_vol);
                if !ask_text.is_empty() {
                    text_labels.push((
                        egui::pos2(content_mid + pad, y_center),
                        egui::Align2::LEFT_CENTER,
                        ask_text,
                        font,
                        colors::BULLISH,
                    ));
                }
            }
        }

        // --- Stacked imbalance markers ---
        for (start_tick, end_tick) in &stacked {
            let top_price = (*end_tick as f64 + 0.5) * bar.cluster_size;
            let bot_price = (*start_tick as f64 - 0.5) * bar.cluster_size;
            let y1 = state.price_to_y(top_price, rect);
            let y2 = state.price_to_y(bot_price, rect);
            let y_top = y1.min(y2);
            let y_bot = y1.max(y2);

            let is_buy = bar
                .levels
                .get(start_tick)
                .is_some_and(|l| l.is_buy_imbalance());

            let marker_x = if is_buy {
                content_x_end - 2.0
            } else {
                x_start + 2.0
            };
            let marker_color = if is_buy {
                colors::BULLISH_BRIGHT
            } else {
                colors::BEARISH_BRIGHT
            };

            shapes.push(egui::Shape::line_segment(
                [egui::pos2(marker_x, y_top), egui::pos2(marker_x, y_bot)],
                Stroke::new(2.5, marker_color),
            ));
        }

        // --- Delta summary bar on right edge ---
        if options.show_delta_bar {
            let total_delta = bar.total_delta();
            let total_vol = bar.total_volume();

            if total_vol > 0.0 {
                let delta_pct = (total_delta.abs() / total_vol).clamp(0.0, 1.0) as f32;
                let bar_color = if total_delta >= 0.0 {
                    colors::BULLISH
                } else {
                    colors::BEARISH
                };

                let delta_bar_x = x_end - DELTA_BAR_WIDTH;

                // Background.
                let delta_bg = Rect::from_min_max(
                    egui::pos2(delta_bar_x, rect.top()),
                    egui::pos2(x_end, rect.bottom()),
                );
                shapes.push(egui::Shape::rect_filled(
                    delta_bg,
                    0.0,
                    Color32::from_rgba_premultiplied(0, 0, 0, 60),
                ));

                // Fill proportional to |delta|/volume.
                let center_y = rect.center().y;
                let max_half = rect.height() * 0.45;
                let fill_half = max_half * delta_pct;

                let (fill_top, fill_bot) = if total_delta >= 0.0 {
                    (center_y - fill_half, center_y)
                } else {
                    (center_y, center_y + fill_half)
                };

                let delta_fill = Rect::from_min_max(
                    egui::pos2(delta_bar_x + 1.0, fill_top),
                    egui::pos2(x_end - 1.0, fill_bot),
                );
                shapes.push(egui::Shape::rect_filled(delta_fill, 1.0, bar_color));
            }
        }
    }

    painter.extend(shapes);

    for (pos, anchor, text, font, color) in text_labels {
        painter.text(pos, anchor, text, font, color);
    }
}

/// Blend between bearish (red) and bullish (green) based on delta_ratio (-1..1).
fn blend_delta_color(delta_ratio: f64, intensity: f32) -> Color32 {
    let t = ((delta_ratio + 1.0) / 2.0).clamp(0.0, 1.0) as f32;

    let r = lerp_f32(FILL_BEARISH.r() as f32, FILL_BULLISH.r() as f32, t) * intensity;
    let g = lerp_f32(FILL_BEARISH.g() as f32, FILL_BULLISH.g() as f32, t) * intensity;
    let b = lerp_f32(FILL_BEARISH.b() as f32, FILL_BULLISH.b() as f32, t) * intensity;
    let a = lerp_f32(FILL_BEARISH.a() as f32, FILL_BULLISH.a() as f32, t) * intensity.max(0.4);

    Color32::from_rgba_premultiplied(
        r.clamp(0.0, 255.0) as u8,
        g.clamp(0.0, 255.0) as u8,
        b.clamp(0.0, 255.0) as u8,
        a.clamp(0.0, 255.0) as u8,
    )
}

fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Compute value area: range of ticks containing `pct` of total volume.
fn compute_value_area(
    levels: &BTreeMap<i64, FootprintLevel>,
    pct: f64,
) -> Option<(i64, i64)> {
    if levels.is_empty() {
        return None;
    }

    let total_vol: f64 = levels.values().map(|l| l.total()).sum();
    if total_vol <= 0.0 {
        return None;
    }

    let target = total_vol * pct;

    let poc_tick = levels
        .iter()
        .max_by(|a, b| {
            a.1.total()
                .partial_cmp(&b.1.total())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(&t, _)| t)?;

    let ticks: Vec<i64> = levels.keys().copied().collect();
    let poc_idx = ticks.iter().position(|&t| t == poc_tick)?;

    let mut accumulated = levels[&poc_tick].total();
    let mut low_idx = poc_idx;
    let mut high_idx = poc_idx;

    while accumulated < target && (low_idx > 0 || high_idx < ticks.len() - 1) {
        let vol_below = if low_idx > 0 {
            levels[&ticks[low_idx - 1]].total()
        } else {
            0.0
        };
        let vol_above = if high_idx < ticks.len() - 1 {
            levels[&ticks[high_idx + 1]].total()
        } else {
            0.0
        };

        if vol_below >= vol_above && low_idx > 0 {
            low_idx -= 1;
            accumulated += vol_below;
        } else if high_idx < ticks.len() - 1 {
            high_idx += 1;
            accumulated += vol_above;
        } else if low_idx > 0 {
            low_idx -= 1;
            accumulated += vol_below;
        } else {
            break;
        }
    }

    Some((ticks[low_idx], ticks[high_idx]))
}

/// Check if a level is imbalanced.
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
    if vol >= 1_000_000.0 {
        format!("{:.1}M", vol / 1_000_000.0)
    } else if vol >= 1000.0 {
        format!("{:.1}k", vol / 1000.0)
    } else if vol >= 1.0 {
        format!("{:.1}", vol)
    } else if vol > 0.0 {
        format!("{:.3}", vol)
    } else {
        String::new()
    }
}
