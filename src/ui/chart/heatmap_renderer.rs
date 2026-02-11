#![allow(dead_code)]

use eframe::egui::{self, Rect, Stroke, StrokeKind};

use crate::engine::snapshot::HeatmapSnapshotTile;
use crate::ui::chart::chart_state::ChartState;
use crate::ui::chart::color_gradient::{HeatmapColorScheme, heatmap_color, sweep_color};

/// Settings for heatmap rendering.
#[derive(Debug, Clone)]
pub struct HeatmapRenderSettings {
    pub color_scheme: HeatmapColorScheme,
    pub opacity: f32,
    pub sweep_highlight: bool,
    pub show_persistence_glow: bool,
}

impl Default for HeatmapRenderSettings {
    fn default() -> Self {
        Self {
            color_scheme: HeatmapColorScheme::CoolHot,
            opacity: 0.7,
            sweep_highlight: true,
            show_persistence_glow: true,
        }
    }
}

/// Render heatmap tiles on a chart area.
///
/// Each tile is mapped from (time_bucket, tick_index) to a colored rectangle.
/// Tiles are colored by cumulative quantity normalized against `max_qty`.
pub fn render_heatmap(
    painter: &egui::Painter,
    rect: Rect,
    tiles: &[HeatmapSnapshotTile],
    max_qty: f64,
    tick_size: f64,
    bucket_ms: i64,
    state: &ChartState,
    settings: &HeatmapRenderSettings,
    is_dragging: bool,
) {
    if tiles.is_empty() || max_qty <= 0.0 || tick_size <= 0.0 || bucket_ms <= 0 {
        return;
    }

    // LOD: During drag, skip every other tile for performance.
    let skip_step = if is_dragging { 2 } else { 1 };
    let min_tile_width = if is_dragging { 1.0_f32 } else { 0.5 };

    for (i, tile) in tiles.iter().enumerate() {
        if i % skip_step != 0 {
            continue;
        }

        let ts_start = tile.time_bucket * bucket_ms;
        let ts_end = ts_start + bucket_ms;

        // Skip tiles outside the visible time range.
        if ts_end < state.visible_start_ts || ts_start > state.visible_end_ts {
            continue;
        }

        let price = tile.tick_index as f64 * tick_size;
        let price_top = price + tick_size * 0.5;
        let price_bottom = price - tick_size * 0.5;

        // Skip tiles outside the visible price range.
        if price_bottom > state.price_high || price_top < state.price_low {
            continue;
        }

        let x_start = state.ts_to_x(ts_start, rect).max(rect.left());
        let x_end = state.ts_to_x(ts_end, rect).min(rect.right());
        let y_top = state.price_to_y(price_top, rect).max(rect.top());
        let y_bottom = state.price_to_y(price_bottom, rect).min(rect.bottom());

        // Skip very small tiles.
        if (x_end - x_start) < min_tile_width || (y_bottom - y_top) < min_tile_width {
            continue;
        }

        let tile_rect = Rect::from_min_max(egui::pos2(x_start, y_top), egui::pos2(x_end, y_bottom));

        // Color based on intensity.
        let intensity = tile.cumulative_qty / max_qty;

        // Persistence boost: tiles with high persistence render slightly brighter.
        let persistence_boost = if settings.show_persistence_glow && !is_dragging {
            (tile.persistence_count as f64 / 10.0).min(0.15)
        } else {
            0.0
        };
        let boosted_intensity = (intensity + persistence_boost).min(1.0);

        let color = heatmap_color(boosted_intensity, settings.color_scheme, settings.opacity);

        if color.a() > 0 {
            painter.rect_filled(tile_rect, 0.0, color);
        }

        // Sweep highlight (orange border).
        if tile.swept && settings.sweep_highlight && !is_dragging {
            let sweep_stroke = Stroke::new(1.5, sweep_color());
            painter.rect_stroke(tile_rect, 0.0, sweep_stroke, StrokeKind::Outside);
        }
    }
}

/// Render heatmap as an overlay on the candle chart (reduced opacity).
pub fn render_heatmap_overlay(
    painter: &egui::Painter,
    rect: Rect,
    tiles: &[HeatmapSnapshotTile],
    max_qty: f64,
    tick_size: f64,
    bucket_ms: i64,
    state: &ChartState,
    is_dragging: bool,
) {
    let settings = HeatmapRenderSettings {
        opacity: 0.3, // Reduced for overlay mode.
        sweep_highlight: true,
        show_persistence_glow: false,
        ..Default::default()
    };

    render_heatmap(
        painter,
        rect,
        tiles,
        max_qty,
        tick_size,
        bucket_ms,
        state,
        &settings,
        is_dragging,
    );
}
