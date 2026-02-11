#![allow(dead_code)]

use eframe::egui;

use crate::config::Timeframe;
use crate::engine::snapshot::{ComputeSnapshot, HeatmapSnapshotTile};
use crate::theme::colors;
use crate::ui::chart::heatmap_renderer::{self, HeatmapRenderSettings};
use crate::ui::chart::{ChartState, crosshair, grid, interaction, price_axis};

/// Render the standalone heatmap panel (Bookmap-style).
pub fn show_heatmap_panel(
    ui: &mut egui::Ui,
    chart_state: &mut ChartState,
    tiles: &[HeatmapSnapshotTile],
    max_qty: f64,
    tick_size: f64,
    bucket_ms: i64,
    active_tf: &mut Timeframe,
) {
    let full_rect = ui.available_rect_before_wrap();
    let rect = price_axis::show_price_axis(ui, full_rect, chart_state);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, colors::BG_BASE);

    // Grid.
    grid::render_grid(&painter, rect, chart_state);

    // Heatmap tiles.
    if tiles.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Waiting for order book data...",
            egui::FontId::proportional(14.0),
            colors::TEXT_SECONDARY,
        );
    }

    let settings = HeatmapRenderSettings::default();
    heatmap_renderer::render_heatmap(
        &painter,
        rect,
        tiles,
        max_qty,
        tick_size,
        bucket_ms,
        chart_state,
        &settings,
        chart_state.is_dragging,
    );

    // Crosshair.
    let mouse_pos = ui.input(|i| i.pointer.hover_pos());
    crosshair::render_crosshair(&painter, rect, chart_state, mouse_pos);

    // Interaction.
    interaction::handle_chart_interaction(ui, rect, chart_state, active_tf);
}
