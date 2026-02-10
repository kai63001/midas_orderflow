#![allow(dead_code)]

use eframe::egui;

use crate::config::Timeframe;
use crate::theme::colors;
use crate::ui::chart::{ChartState, crosshair, cvd_renderer, grid, interaction};

/// Render the CVD (cumulative volume delta) panel.
///
/// Shares the same `ChartState` X-axis as the candle/footprint panels.
/// Y-axis is auto-scaled to the visible CVD range.
pub fn show_cvd_panel(
    ui: &mut egui::Ui,
    chart_state: &mut ChartState,
    cvd_history: &[(i64, f64)],
    active_tf: &mut Timeframe,
) {
    let rect = ui.available_rect_before_wrap();
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, colors::BG_BASE);

    // Time grid only (vertical lines); horizontal grid is handled by cvd_renderer.
    grid::render_grid(&painter, rect, chart_state);

    // CVD line.
    cvd_renderer::render_cvd(&painter, rect, cvd_history, chart_state);

    // Crosshair.
    let mouse_pos = ui.input(|i| i.pointer.hover_pos());
    crosshair::render_crosshair(&painter, rect, chart_state, mouse_pos);

    // Interaction.
    interaction::handle_chart_interaction(ui, rect, chart_state, active_tf);
}
