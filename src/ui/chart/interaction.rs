#![allow(dead_code)]

use eframe::egui::{self, Rect};

use crate::config::Timeframe;
use crate::theme::colors;

use super::chart_state::ChartState;

/// Handle mouse interaction (pan, zoom, crosshair pin, right-click menu) within a chart pane.
///
/// Returns the `egui::Response` for the allocated interaction area.
pub fn handle_chart_interaction(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut ChartState,
    active_tf: &mut Timeframe,
) -> egui::Response {
    let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());

    // --- Drag = pan ---
    if response.dragged() {
        state.is_dragging = true;
        let delta_px = response.drag_delta();

        // Horizontal drag -> time pan.
        if delta_px.x.abs() > 0.1 {
            let duration = state.visible_duration() as f64;
            let px_to_ms = duration / rect.width() as f64;
            let delta_ts = (-delta_px.x as f64 * px_to_ms) as i64;
            state.pan(delta_ts);
        }

        // Vertical drag -> price pan (shift price window).
        if delta_px.y.abs() > 0.1 {
            let price_range = state.price_high - state.price_low;
            let px_to_price = price_range / rect.height() as f64;
            let delta_price = delta_px.y as f64 * px_to_price;
            state.price_low += delta_price;
            state.price_high += delta_price;
            // Disable auto-scale when user manually pans price.
            state.auto_scale_price = false;
        }
    } else {
        state.is_dragging = false;
    }

    // --- Scroll = zoom ---
    let scroll_delta = ui.input(|i| i.smooth_scroll_delta);
    if scroll_delta.y.abs() > 0.1 && response.hovered() {
        let zoom_factor = if scroll_delta.y > 0.0 {
            1.15
        } else {
            1.0 / 1.15
        };

        // Zoom centered on the mouse position.
        if let Some(pointer_pos) = ui.input(|i| i.pointer.hover_pos()) {
            let center_ts = state.x_to_ts(pointer_pos.x, rect);
            state.zoom(zoom_factor, center_ts);
        }
    }

    // --- Click = pin crosshair ---
    if response.clicked()
        && let Some(pointer_pos) = ui.input(|i| i.pointer.hover_pos())
    {
        let ts = state.x_to_ts(pointer_pos.x, rect);
        let price = state.y_to_price(pointer_pos.y, rect);
        state.crosshair_pos = Some((ts, price));
    }

    // --- Hover = update crosshair position ---
    if response.hovered()
        && let Some(pointer_pos) = ui.input(|i| i.pointer.hover_pos())
    {
        // Only update live crosshair; pinned crosshair is set by click.
        state.crosshair_pos = Some((
            state.x_to_ts(pointer_pos.x, rect),
            state.y_to_price(pointer_pos.y, rect),
        ));
    }

    // --- Double-click = reset auto-scale ---
    if response.double_clicked() {
        state.auto_scale_price = true;
        state.auto_follow = true;
    }

    // --- Right-click = context menu ---
    response.context_menu(|ui| {
        ui.style_mut().visuals.widgets.noninteractive.bg_fill = colors::BG_ELEVATED;

        // Timeframe submenu
        ui.menu_button("Timeframe", |ui| {
            for tf in Timeframe::ALL_DISPLAY {
                let label = format!("{tf}");
                if ui.selectable_label(*active_tf == tf, &label).clicked() {
                    *active_tf = tf;
                    ui.close();
                }
            }
        });

        ui.separator();

        if ui.button("Reset Position").clicked() {
            state.auto_follow = true;
            state.auto_scale_price = true;
            ui.close();
        }
        if ui.button("Auto Scale Price").clicked() {
            state.auto_scale_price = true;
            ui.close();
        }
    });

    response
}
