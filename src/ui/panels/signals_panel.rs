#![allow(dead_code)]

use eframe::egui;

use crate::signals::regime::Regime;
use crate::signals::signal_types::{Signal, SignalDirection};
use crate::theme::colors;
use crate::ui::state::{PlannerMode, UIState};

/// Render the signals panel with active signal list and regime info.
pub fn show_signals_panel(
    ui: &mut egui::Ui,
    signals: &[Signal],
    regime: Regime,
    ui_state: &mut UIState,
) {
    ui.spacing_mut().item_spacing.y = 4.0;

    // Regime badge header.
    ui.horizontal(|ui| {
        let regime_color = match regime {
            Regime::TrendUp => colors::BULLISH,
            Regime::TrendDown => colors::BEARISH,
            Regime::Balanced => colors::ACCENT_PRIMARY,
            Regime::HighVolChaos => colors::WARNING,
        };

        let regime_text = format!("{}", regime);
        ui.colored_label(
            regime_color,
            egui::RichText::new(&regime_text).strong().monospace(),
        );
        ui.separator();
        ui.label(
            egui::RichText::new(format!("{} signals", signals.len()))
                .monospace()
                .color(colors::TEXT_SECONDARY),
        );
    });

    ui.separator();

    if signals.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new("No active signals")
                    .color(colors::TEXT_SECONDARY)
                    .italics(),
            );
        });
        return;
    }

    // Signal list.
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for signal in signals.iter().rev() {
                let is_selected = ui_state.active_signal_id == Some(signal.id);
                let frame_color = if is_selected {
                    colors::ACCENT_PRIMARY
                } else {
                    colors::BORDER
                };

                let response = egui::Frame::NONE
                    .stroke(egui::Stroke::new(
                        if is_selected { 2.0 } else { 1.0 },
                        frame_color,
                    ))
                    .inner_margin(egui::Margin::same(6))
                    .outer_margin(egui::Margin::symmetric(0, 2))
                    .corner_radius(4.0)
                    .fill(if is_selected {
                        egui::Color32::from_rgba_unmultiplied(240, 140, 20, 15)
                    } else {
                        colors::BG_PANEL
                    })
                    .show(ui, |ui| {
                        render_signal_row(ui, signal, is_selected);
                    });

                // Click to select signal.
                if response.response.interact(egui::Sense::click()).clicked() {
                    if is_selected {
                        // Deselect.
                        ui_state.active_signal_id = None;
                        ui_state.pinned_crosshair = None;
                    } else {
                        ui_state.active_signal_id = Some(signal.id);
                        ui_state.pinned_crosshair = Some((signal.anchor_ts, signal.anchor_price));
                        ui_state.planner_mode = PlannerMode::LinkedToSignal;
                    }
                }
            }
        });
}

fn render_signal_row(ui: &mut egui::Ui, signal: &Signal, _is_selected: bool) {
    ui.horizontal(|ui| {
        // Direction arrow.
        let dir_color = match signal.direction {
            SignalDirection::Long => colors::BULLISH,
            SignalDirection::Short => colors::BEARISH,
        };
        let dir_text = match signal.direction {
            SignalDirection::Long => "LONG",
            SignalDirection::Short => "SHORT",
        };
        ui.colored_label(
            dir_color,
            egui::RichText::new(dir_text)
                .strong()
                .monospace()
                .size(11.0),
        );

        // Signal type.
        ui.label(
            egui::RichText::new(format!("{}", signal.signal_type))
                .monospace()
                .size(11.0)
                .color(colors::TEXT_PRIMARY),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Score badge.
            let score = signal.total_score();
            let score_color = if score >= 80 {
                colors::BULLISH
            } else if score >= 60 {
                colors::ACCENT_PRIMARY
            } else {
                colors::TEXT_SECONDARY
            };
            ui.colored_label(
                score_color,
                egui::RichText::new(format!("{}", score))
                    .strong()
                    .monospace()
                    .size(12.0),
            );

            // Price.
            ui.label(
                egui::RichText::new(format!("{:.2}", signal.anchor_price))
                    .monospace()
                    .size(10.0)
                    .color(colors::TEXT_SECONDARY),
            );
        });
    });

    // Score breakdown bar.
    ui.horizontal(|ui| {
        let total_width = ui.available_width();
        let s = &signal.score;
        let total = s.total().max(1) as f32;

        let ctx_w = total_width * (s.context as f32 / total);
        let loc_w = total_width * (s.location as f32 / total);
        let trg_w = total_width * (s.trigger as f32 / total);
        let qual_w = total_width * (s.quality as f32 / total);

        let bar_height = 3.0;
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(total_width, bar_height), egui::Sense::hover());

        let painter = ui.painter();
        let mut x = rect.left();

        // Context (blue-ish).
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(ctx_w, bar_height)),
            0.0,
            egui::Color32::from_rgb(70, 130, 200),
        );
        x += ctx_w;

        // Location (teal).
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(loc_w, bar_height)),
            0.0,
            egui::Color32::from_rgb(60, 180, 140),
        );
        x += loc_w;

        // Trigger (orange).
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(trg_w, bar_height)),
            0.0,
            colors::ACCENT_PRIMARY,
        );
        x += trg_w;

        // Quality (gray).
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(qual_w, bar_height)),
            0.0,
            colors::TEXT_SECONDARY,
        );
    });

    // Why list (collapsed by default, expanded for selected).
    if !signal.why.is_empty() {
        for reason in &signal.why {
            ui.label(
                egui::RichText::new(format!("  {}", reason))
                    .monospace()
                    .size(9.0)
                    .color(colors::TEXT_SECONDARY),
            );
        }
    }
}
