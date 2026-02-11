#![allow(dead_code)]

use eframe::egui;

use crate::config::Timeframe;
use crate::engine::footprint::FootprintBar;
use crate::theme::colors;
use crate::ui::chart::footprint_renderer::FootprintRenderOptions;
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
    imbalance_ratio: f64,
    show_poc: bool,
    show_value_area: bool,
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

    let mut combined: Vec<FootprintBar> = footprint_bars.to_vec();
    if let Some(building) = building_footprint {
        combined.push(building.clone());
    }

    // Grid.
    grid::render_grid(&painter, rect, chart_state);

    // Footprint bars with configurable options.
    let options = FootprintRenderOptions {
        imbalance_ratio,
        show_poc,
        show_value_area,
        show_delta_bar: true,
    };

    footprint_renderer::render_footprint(
        &painter,
        rect,
        &combined,
        chart_state,
        chart_state.is_dragging,
        &options,
    );

    // Summary stats overlay (top-left corner).
    if has_data {
        render_footprint_summary(&painter, rect, &combined);
    }

    // Crosshair.
    let mouse_pos = ui.input(|i| i.pointer.hover_pos());
    crosshair::render_crosshair(&painter, rect, chart_state, mouse_pos);

    // Interaction (synced with candle panel via shared ChartState).
    interaction::handle_chart_interaction(ui, rect, chart_state, active_tf);
}

/// Render footprint summary stats in the top-left corner.
fn render_footprint_summary(painter: &egui::Painter, rect: egui::Rect, bars: &[FootprintBar]) {
    // Calculate aggregate stats from visible bars.
    let total_vol: f64 = bars.iter().map(|b| b.total_volume()).sum();
    let total_delta: f64 = bars.iter().map(|b| b.total_delta()).sum();

    let font = egui::FontId::monospace(colors::FONT_SMALL);
    let x = rect.left() + 6.0;
    let mut y = rect.top() + 6.0;

    // Volume.
    let vol_text = if total_vol >= 1_000_000.0 {
        format!("Vol: {:.1}M", total_vol / 1_000_000.0)
    } else if total_vol >= 1000.0 {
        format!("Vol: {:.1}k", total_vol / 1000.0)
    } else {
        format!("Vol: {:.1}", total_vol)
    };

    // Background for readability.
    let bg_rect = egui::Rect::from_min_size(
        egui::pos2(x - 3.0, y - 2.0),
        egui::vec2(90.0, 28.0),
    );
    painter.rect_filled(bg_rect, 4.0, egui::Color32::from_rgba_premultiplied(22, 22, 26, 200));

    painter.text(
        egui::pos2(x, y),
        egui::Align2::LEFT_TOP,
        &vol_text,
        font.clone(),
        colors::TEXT_SECONDARY,
    );
    y += 14.0;

    // Delta.
    let delta_color = if total_delta >= 0.0 {
        colors::BULLISH
    } else {
        colors::BEARISH
    };
    let delta_sign = if total_delta >= 0.0 { "+" } else { "" };
    let delta_text = if total_delta.abs() >= 1000.0 {
        format!("{}{}{:.1}k", '\u{0394}', delta_sign, total_delta / 1000.0)
    } else {
        format!("{}{}{:.1}", '\u{0394}', delta_sign, total_delta)
    };

    painter.text(
        egui::pos2(x, y),
        egui::Align2::LEFT_TOP,
        &delta_text,
        font,
        delta_color,
    );
}
