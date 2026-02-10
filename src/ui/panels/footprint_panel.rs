#![allow(dead_code)]

use eframe::egui;

use crate::config::Timeframe;
use crate::engine::footprint::FootprintBar;
use crate::theme::colors;
use crate::ui::chart::{ChartState, crosshair, footprint_renderer, grid, interaction, price_axis};

/// Render the footprint chart panel.
///
/// Shares the same `ChartState` as the candle panel so that X-axis (time)
/// panning and zooming are perfectly synchronized.
pub fn show_footprint_panel(
    ui: &mut egui::Ui,
    chart_state: &mut ChartState,
    footprint_bars: &[FootprintBar],
    building_footprint: Option<&FootprintBar>,
    active_tf: &mut Timeframe,
) {
    // Split off the price axis gutter.
    let full_rect = ui.available_rect_before_wrap();
    let rect = price_axis::show_price_axis(ui, full_rect, chart_state);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, colors::BG_BASE);

    // Combine completed + building footprint bars for display.
    let has_data = !footprint_bars.is_empty() || building_footprint.is_some();

    if !has_data {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Waiting for trade data...",
            egui::FontId::proportional(14.0),
            colors::TEXT_SECONDARY,
        );
    }

    // Build a combined slice: completed bars + optional building bar.
    let mut combined: Vec<FootprintBar> = footprint_bars.to_vec();
    if let Some(building) = building_footprint {
        combined.push(building.clone());
    }

    // Grid.
    grid::render_grid(&painter, rect, chart_state);

    // Footprint bars with LOD based on drag state.
    footprint_renderer::render_footprint(
        &painter,
        rect,
        &combined,
        chart_state,
        chart_state.is_dragging,
    );

    // Crosshair.
    let mouse_pos = ui.input(|i| i.pointer.hover_pos());
    crosshair::render_crosshair(&painter, rect, chart_state, mouse_pos);

    // Interaction (synced with candle panel via shared ChartState).
    interaction::handle_chart_interaction(ui, rect, chart_state, active_tf);
}
