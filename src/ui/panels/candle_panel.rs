#![allow(dead_code)]

use eframe::egui;

use crate::config::Timeframe;
use crate::engine::snapshot::HeatmapSnapshotTile;
use crate::planner::suggestions::TradePlan;
use crate::signals::signal_types::{Signal, SignalDirection};
use crate::theme::colors;
use crate::types::Bar;
use crate::ui::chart::{
    ChartState, candle_renderer, crosshair, grid, heatmap_renderer, interaction, overlays,
    price_axis,
};

/// Extended candle panel options for overlays.
pub struct CandlePanelOverlays<'a> {
    /// When true, render heatmap overlay behind candles.
    pub show_heatmap_overlay: bool,
    pub heatmap_tiles: &'a [HeatmapSnapshotTile],
    pub heatmap_max_qty: f64,
    pub heatmap_tick_size: f64,
    pub heatmap_bucket_ms: i64,
    /// Signals to render as markers on the chart.
    pub signals: &'a [Signal],
    /// Active signal ID for highlight ring.
    pub active_signal_id: Option<u64>,
    /// Trade plan to render level lines.
    pub trade_plan: Option<&'a TradePlan>,
}

/// Render the candlestick chart panel.
///
/// This is the primary chart pane. It orchestrates grid, candles, overlays,
/// crosshair, and mouse interaction within a single allocated region.
pub fn show_candle_panel(
    ui: &mut egui::Ui,
    chart_state: &mut ChartState,
    bars: &[Bar],
    vwap: f64,
    last_price: Option<f64>,
    active_tf: &mut Timeframe,
    panel_overlays: Option<&CandlePanelOverlays<'_>>,
) {
    // Fill available space and split off the price axis gutter.
    let full_rect = ui.available_rect_before_wrap();
    let rect = price_axis::show_price_axis(ui, full_rect, chart_state);

    // Paint background.
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, colors::BG_BASE);

    // Auto-scale price axis if enabled.
    if chart_state.auto_scale_price {
        chart_state.auto_fit_price(bars);
    }

    // 1. Grid (behind everything).
    grid::render_grid(&painter, rect, chart_state);

    // 2. Overlays (VWAP, key levels — behind candles for visual layering).
    let empty_levels: &[(f64, &str)] = &[];
    overlays::render_overlays(&painter, rect, chart_state, vwap, empty_levels);

    // 2a. Heatmap overlay (behind candles, reduced opacity).
    if let Some(ov) = panel_overlays {
        if ov.show_heatmap_overlay && !ov.heatmap_tiles.is_empty() {
            heatmap_renderer::render_heatmap_overlay(
                &painter,
                rect,
                ov.heatmap_tiles,
                ov.heatmap_max_qty,
                ov.heatmap_tick_size,
                ov.heatmap_bucket_ms,
                chart_state,
                chart_state.is_dragging,
            );
        }
    }

    // 2b. Last price line.
    if let Some(price) = last_price {
        overlays::render_last_price(&painter, rect, chart_state, price);
    }

    // 2c. Trade plan levels (entry zone, SL, TP1/TP2).
    if let Some(ov) = panel_overlays {
        if let Some(plan) = ov.trade_plan {
            overlays::render_plan_levels(&painter, rect, chart_state, plan);
        }
    }

    // 3. Candles.
    if bars.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Waiting for trade data...",
            egui::FontId::proportional(14.0),
            colors::TEXT_SECONDARY,
        );
    }
    candle_renderer::render_candles(&painter, rect, bars, chart_state);

    // 3b. Signal markers on chart.
    if let Some(ov) = panel_overlays {
        if !ov.signals.is_empty() {
            let signal_tuples: Vec<(i64, f64, bool)> = ov
                .signals
                .iter()
                .map(|s| {
                    (
                        s.anchor_ts,
                        s.anchor_price,
                        s.direction == SignalDirection::Long,
                    )
                })
                .collect();
            overlays::render_signal_markers(&painter, rect, chart_state, &signal_tuples);

            // Highlight active signal with an orange ring.
            if let Some(active_id) = ov.active_signal_id {
                if let Some(sig) = ov.signals.iter().find(|s| s.id == active_id) {
                    let x = chart_state.ts_to_x(sig.anchor_ts, rect);
                    let y = chart_state.price_to_y(sig.anchor_price, rect);
                    if x >= rect.left()
                        && x <= rect.right()
                        && y >= rect.top()
                        && y <= rect.bottom()
                    {
                        painter.circle_stroke(
                            egui::pos2(x, y),
                            10.0,
                            egui::Stroke::new(2.0, colors::ACCENT_PRIMARY),
                        );
                    }
                }
            }
        }
    }

    // 4. Crosshair (on top of everything).
    let mouse_pos = ui.input(|i| i.pointer.hover_pos());
    crosshair::render_crosshair(&painter, rect, chart_state, mouse_pos);

    // 5. Handle interaction (pan, zoom, click-to-pin, TF menu).
    interaction::handle_chart_interaction(ui, rect, chart_state, active_tf);
}
