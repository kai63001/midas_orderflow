#![allow(dead_code)]

use eframe::egui::{self, FontId, Rect, Stroke};

use crate::theme::colors;

use super::chart_state::ChartState;

/// Width of the price axis gutter in pixels.
pub const GUTTER_WIDTH: f32 = 60.0;

/// Render the price axis gutter on the right side of the chart and handle
/// drag-to-scale interaction (like TradingView).
///
/// Returns the narrowed chart rect (the area to the left of the gutter)
/// where candles/footprint/grid should be rendered.
pub fn show_price_axis(ui: &mut egui::Ui, full_rect: Rect, state: &mut ChartState) -> Rect {
    let chart_rect = Rect::from_min_max(
        full_rect.min,
        egui::pos2(full_rect.right() - GUTTER_WIDTH, full_rect.bottom()),
    );
    let gutter_rect = Rect::from_min_max(
        egui::pos2(full_rect.right() - GUTTER_WIDTH, full_rect.top()),
        full_rect.max,
    );

    let painter = ui.painter_at(gutter_rect);

    // Background — slightly distinct from chart area.
    painter.rect_filled(gutter_rect, 0.0, colors::BG_PANEL);

    // Left border line.
    painter.line_segment(
        [gutter_rect.left_top(), gutter_rect.left_bottom()],
        Stroke::new(1.0, colors::BORDER),
    );

    // Price labels.
    render_price_labels(&painter, gutter_rect, state);

    // Interaction: drag vertically to scale the price axis.
    let response = ui.allocate_rect(gutter_rect, egui::Sense::click_and_drag());

    if response.dragged() {
        let delta_y = response.drag_delta().y;
        if delta_y.abs() > 0.1 {
            // Drag down = zoom out (expand range), drag up = zoom in (narrow range).
            let factor = 1.0 - delta_y as f64 * 0.005;
            let center = (state.price_high + state.price_low) / 2.0;
            state.zoom_price(factor, center);
        }
    }

    // Double-click to reset auto-scale.
    if response.double_clicked() {
        state.auto_scale_price = true;
    }

    // Vertical resize cursor on hover.
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }

    chart_rect
}

/// Render price labels inside the gutter at grid-aligned prices.
fn render_price_labels(painter: &egui::Painter, gutter_rect: Rect, state: &ChartState) {
    let font = FontId::monospace(9.0);
    let label_color = colors::TEXT_SECONDARY;

    let price_range = state.price_high - state.price_low;
    let price_step = nice_price_step(price_range, gutter_rect.height());
    if price_step <= 0.0 {
        return;
    }

    let first = (state.price_low / price_step).ceil() * price_step;
    let mut price = first;
    while price < state.price_high {
        // price_to_y works correctly here because gutter_rect shares top/bottom with chart.
        let y = state.price_to_y(price, gutter_rect);
        if y > gutter_rect.top() + 6.0 && y < gutter_rect.bottom() - 6.0 {
            painter.text(
                egui::pos2(gutter_rect.left() + 6.0, y),
                egui::Align2::LEFT_CENTER,
                format_price(price),
                font.clone(),
                label_color,
            );
        }
        price += price_step;
    }
}

/// Choose a "nice" price step so that roughly 5-10 lines appear on screen.
fn nice_price_step(price_range: f64, height_px: f32) -> f64 {
    if price_range <= 0.0 || height_px <= 0.0 {
        return 0.0;
    }
    let raw = price_range / 6.0;
    nice_round(raw)
}

/// Round a value to a "nice" number (1, 2, 5 series).
fn nice_round(val: f64) -> f64 {
    if val <= 0.0 {
        return 0.0;
    }
    let exp = val.log10().floor();
    let base = 10.0_f64.powf(exp);
    let frac = val / base;

    let nice = if frac <= 1.5 {
        1.0
    } else if frac <= 3.5 {
        2.0
    } else if frac <= 7.5 {
        5.0
    } else {
        10.0
    };

    nice * base
}

/// Format a price for the axis label.
fn format_price(price: f64) -> String {
    if price.abs() >= 1000.0 {
        format!("{price:.1}")
    } else if price.abs() >= 1.0 {
        format!("{price:.2}")
    } else {
        format!("{price:.4}")
    }
}
