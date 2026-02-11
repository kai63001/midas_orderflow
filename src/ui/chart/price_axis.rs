#![allow(dead_code)]

use eframe::egui::{self, CornerRadius, FontId, Rect, Stroke, StrokeKind};

use crate::theme::colors;

use super::chart_state::ChartState;

/// Width of the price axis gutter in pixels.
pub const GUTTER_WIDTH: f32 = 72.0;

/// Render the price axis gutter on the right side of the chart and handle
/// drag-to-scale interaction.
///
/// Returns the narrowed chart rect.
pub fn show_price_axis(ui: &mut egui::Ui, full_rect: Rect, state: &mut ChartState) -> Rect {
    show_price_axis_with_last_price(ui, full_rect, state, None)
}

/// Render price axis with optional last traded price indicator.
pub fn show_price_axis_with_last_price(
    ui: &mut egui::Ui,
    full_rect: Rect,
    state: &mut ChartState,
    last_price: Option<f64>,
) -> Rect {
    let chart_rect = Rect::from_min_max(
        full_rect.min,
        egui::pos2(full_rect.right() - GUTTER_WIDTH, full_rect.bottom()),
    );
    let gutter_rect = Rect::from_min_max(
        egui::pos2(full_rect.right() - GUTTER_WIDTH, full_rect.top()),
        full_rect.max,
    );

    let painter = ui.painter_at(gutter_rect);

    // Background.
    painter.rect_filled(gutter_rect, 0.0, colors::BG_PANEL);

    // Left border line.
    painter.line_segment(
        [gutter_rect.left_top(), gutter_rect.left_bottom()],
        Stroke::new(1.0, colors::BORDER),
    );

    // Price labels.
    render_price_labels(&painter, gutter_rect, state);

    // Last traded price indicator.
    if let Some(price) = last_price {
        render_last_price_badge(&painter, gutter_rect, state, price);
    }

    // Interaction: drag vertically to scale the price axis.
    let response = ui.allocate_rect(gutter_rect, egui::Sense::click_and_drag());

    if response.dragged() {
        let delta_y = response.drag_delta().y;
        if delta_y.abs() > 0.1 {
            let factor = 1.0 - delta_y as f64 * 0.005;
            let center = (state.price_high + state.price_low) / 2.0;
            state.zoom_price(factor, center);
        }
    }

    if response.double_clicked() {
        state.auto_scale_price = true;
    }

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }

    chart_rect
}

/// Render price labels inside the gutter at grid-aligned prices.
fn render_price_labels(painter: &egui::Painter, gutter_rect: Rect, state: &ChartState) {
    let font = FontId::monospace(colors::FONT_BODY);
    let label_color = colors::TEXT_SECONDARY;

    let price_range = state.price_high - state.price_low;
    let price_step = nice_price_step(price_range, gutter_rect.height());
    if price_step <= 0.0 {
        return;
    }

    let first = (state.price_low / price_step).ceil() * price_step;
    let mut price = first;
    while price < state.price_high {
        let y = state.price_to_y(price, gutter_rect);
        if y > gutter_rect.top() + 8.0 && y < gutter_rect.bottom() - 8.0 {
            painter.text(
                egui::pos2(gutter_rect.left() + 8.0, y),
                egui::Align2::LEFT_CENTER,
                format_price(price),
                font.clone(),
                label_color,
            );
        }
        price += price_step;
    }
}

/// Render a highlighted badge for the last traded price.
fn render_last_price_badge(
    painter: &egui::Painter,
    gutter_rect: Rect,
    state: &ChartState,
    price: f64,
) {
    let y = state.price_to_y(price, gutter_rect);
    if y < gutter_rect.top() || y > gutter_rect.bottom() {
        return;
    }

    let font = FontId::monospace(colors::FONT_BODY);
    let price_text = format_price(price);
    let galley = painter.layout_no_wrap(price_text.clone(), font.clone(), colors::TEXT_PRIMARY);

    let badge_rect = egui::Rect::from_min_size(
        egui::pos2(gutter_rect.left() + 2.0, y - galley.size().y * 0.5 - 3.0),
        egui::vec2(gutter_rect.width() - 4.0, galley.size().y + 6.0),
    );

    // Badge background with accent color.
    painter.rect_filled(
        badge_rect,
        CornerRadius::same(3),
        colors::ACCENT_PRIMARY_DIM,
    );
    painter.rect_stroke(
        badge_rect,
        CornerRadius::same(3),
        Stroke::new(1.0, colors::ACCENT_PRIMARY),
        StrokeKind::Outside,
    );

    // Arrow indicator on left edge.
    let arrow_y = y;
    let arrow_x = gutter_rect.left();
    painter.line_segment(
        [
            egui::pos2(arrow_x - 4.0, arrow_y),
            egui::pos2(arrow_x + 2.0, arrow_y),
        ],
        Stroke::new(2.0, colors::ACCENT_PRIMARY),
    );

    // Price text.
    painter.text(
        egui::pos2(badge_rect.center().x, y),
        egui::Align2::CENTER_CENTER,
        price_text,
        font,
        colors::TEXT_PRIMARY,
    );

    // Dashed line across chart area.
    let chart_left = gutter_rect.left() - (gutter_rect.left() - 0.0); // painter clips to rect
    painter.line_segment(
        [egui::pos2(0.0, y), egui::pos2(gutter_rect.left(), y)],
        Stroke::new(0.5, colors::LAST_PRICE),
    );
}

fn nice_price_step(price_range: f64, height_px: f32) -> f64 {
    if price_range <= 0.0 || height_px <= 0.0 {
        return 0.0;
    }
    let raw = price_range / 6.0;
    nice_round(raw)
}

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

fn format_price(price: f64) -> String {
    if price.abs() >= 1000.0 {
        format!("{price:.1}")
    } else if price.abs() >= 1.0 {
        format!("{price:.2}")
    } else {
        format!("{price:.4}")
    }
}
