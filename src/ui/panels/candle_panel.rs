#![allow(dead_code)]

use eframe::egui;

use crate::config::Timeframe;
use crate::theme::colors;
use crate::types::Bar;
use crate::ui::chart::{
    ChartState, candle_renderer, crosshair, grid, interaction, overlays, price_axis,
};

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
    //    Pass an empty levels slice for now; the caller can extend this later.
    let empty_levels: &[(f64, &str)] = &[];
    overlays::render_overlays(&painter, rect, chart_state, vwap, empty_levels);

    // 2b. Last price line.
    if let Some(price) = last_price {
        overlays::render_last_price(&painter, rect, chart_state, price);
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

    // 4. Crosshair (on top of everything).
    let mouse_pos = ui.input(|i| i.pointer.hover_pos());
    crosshair::render_crosshair(&painter, rect, chart_state, mouse_pos);

    // 5. Handle interaction (pan, zoom, click-to-pin, TF menu).
    interaction::handle_chart_interaction(ui, rect, chart_state, active_tf);
}
