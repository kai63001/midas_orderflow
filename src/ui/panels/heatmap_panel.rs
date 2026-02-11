#![allow(dead_code)]

use eframe::egui;

use crate::config::Timeframe;
use crate::engine::snapshot::HeatmapSnapshotTile;
use crate::theme::colors;
use crate::ui::chart::color_gradient::HeatmapColorScheme;
use crate::ui::chart::heatmap_renderer::{self, HeatmapRenderSettings};
use crate::ui::chart::{ChartState, crosshair, grid, interaction, price_axis};

/// Render the standalone heatmap panel (Bookmap-style) with inline controls.
pub fn show_heatmap_panel(
    ui: &mut egui::Ui,
    chart_state: &mut ChartState,
    tiles: &[HeatmapSnapshotTile],
    max_qty: f64,
    tick_size: f64,
    bucket_ms: i64,
    active_tf: &mut Timeframe,
    heatmap_opacity: &mut f32,
    heatmap_scheme: &mut HeatmapColorScheme,
) {
    // Inline controls bar at top.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        ui.label(
            egui::RichText::new("HEATMAP")
                .monospace()
                .size(colors::FONT_SMALL)
                .color(colors::ACCENT_PRIMARY)
                .strong(),
        );

        ui.separator();

        // Opacity slider.
        ui.label(
            egui::RichText::new("Opacity")
                .monospace()
                .size(colors::FONT_TINY)
                .color(colors::TEXT_SECONDARY),
        );
        ui.add(
            egui::Slider::new(heatmap_opacity, 0.1..=1.0)
                .show_value(true)
                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
        );

        ui.separator();

        // Color scheme quick-toggle.
        for scheme in [
            HeatmapColorScheme::CoolHot,
            HeatmapColorScheme::Mono,
            HeatmapColorScheme::Traffic,
        ] {
            let is_active = *heatmap_scheme == scheme;
            let label = match scheme {
                HeatmapColorScheme::CoolHot => "Cool",
                HeatmapColorScheme::Mono => "Mono",
                HeatmapColorScheme::Traffic => "Traf",
            };
            let text = egui::RichText::new(label)
                .monospace()
                .size(colors::FONT_TINY);
            let btn = if is_active {
                egui::Button::new(text.color(colors::BG_BASE))
                    .fill(colors::ACCENT_PRIMARY)
                    .corner_radius(egui::CornerRadius::same(8))
            } else {
                egui::Button::new(text.color(colors::TEXT_SECONDARY))
                    .fill(colors::BG_ELEVATED)
                    .corner_radius(egui::CornerRadius::same(8))
            };
            if ui.add(btn).clicked() {
                *heatmap_scheme = scheme;
            }
        }

        // Color legend on the right.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            render_color_legend(ui, *heatmap_scheme);
        });
    });

    // Chart area.
    let full_rect = ui.available_rect_before_wrap();
    let rect = price_axis::show_price_axis(ui, full_rect, chart_state);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, colors::BG_BASE);

    grid::render_grid(&painter, rect, chart_state);

    if tiles.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Waiting for order book data...",
            egui::FontId::proportional(14.0),
            colors::TEXT_SECONDARY,
        );
    }

    let settings = HeatmapRenderSettings {
        color_scheme: *heatmap_scheme,
        opacity: *heatmap_opacity,
        sweep_highlight: true,
    };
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

    let mouse_pos = ui.input(|i| i.pointer.hover_pos());
    crosshair::render_crosshair(&painter, rect, chart_state, mouse_pos);

    interaction::handle_chart_interaction(ui, rect, chart_state, active_tf);
}

/// Render a small color legend bar showing the gradient for the active scheme.
fn render_color_legend(ui: &mut egui::Ui, scheme: HeatmapColorScheme) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(80.0, 12.0), egui::Sense::hover());
    let painter = ui.painter();

    let steps = 20;
    let step_width = rect.width() / steps as f32;

    for i in 0..steps {
        let t = i as f32 / (steps - 1) as f32;
        let color = match scheme {
            HeatmapColorScheme::CoolHot => {
                if t < 0.5 {
                    let f = t * 2.0;
                    egui::Color32::from_rgba_premultiplied(
                        (f * 200.0) as u8,
                        (f * 100.0) as u8,
                        (200.0 - f * 200.0) as u8,
                        200,
                    )
                } else {
                    let f = (t - 0.5) * 2.0;
                    egui::Color32::from_rgba_premultiplied(
                        (200.0 + f * 55.0) as u8,
                        (100.0 - f * 50.0) as u8,
                        0,
                        200,
                    )
                }
            }
            HeatmapColorScheme::Mono => {
                let v = (t * 245.0) as u8;
                egui::Color32::from_rgba_premultiplied(v, (v as f32 * 0.6) as u8, (v as f32 * 0.2) as u8, 200)
            }
            HeatmapColorScheme::Traffic => {
                if t < 0.5 {
                    let f = t * 2.0;
                    egui::Color32::from_rgba_premultiplied(
                        (50.0 + f * 185.0) as u8,
                        (180.0 + f * 0.0) as u8,
                        (50.0 - f * 50.0) as u8,
                        200,
                    )
                } else {
                    let f = (t - 0.5) * 2.0;
                    egui::Color32::from_rgba_premultiplied(
                        (235.0 + f * 20.0) as u8,
                        (180.0 - f * 115.0) as u8,
                        0,
                        200,
                    )
                }
            }
        };

        let cell = egui::Rect::from_min_size(
            egui::pos2(rect.left() + i as f32 * step_width, rect.top()),
            egui::vec2(step_width + 0.5, rect.height()),
        );
        painter.rect_filled(cell, 0.0, color);
    }

    // Border around the legend.
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(2),
        egui::Stroke::new(0.5, colors::BORDER),
        egui::StrokeKind::Outside,
    );

    // Labels.
    painter.text(
        egui::pos2(rect.left() - 2.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        "Low",
        egui::FontId::monospace(7.0),
        colors::TEXT_DISABLED,
    );
    painter.text(
        egui::pos2(rect.right() + 2.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        "High",
        egui::FontId::monospace(7.0),
        colors::TEXT_DISABLED,
    );
}
