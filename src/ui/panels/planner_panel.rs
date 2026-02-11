#![allow(dead_code)]

use eframe::egui;

use crate::planner::suggestions::TradePlan;
use crate::signals::signal_types::SignalDirection;
use crate::theme::colors;
use crate::ui::state::{PlannerMode, UIState};

/// Render the trade planner panel (analysis-only, non-execution).
pub fn show_planner_panel(
    ui: &mut egui::Ui,
    plan: Option<&TradePlan>,
    ui_state: &mut UIState,
    symbol: &str,
) {
    ui.spacing_mut().item_spacing.y = 4.0;

    // Mode header.
    ui.horizontal(|ui| match ui_state.planner_mode {
        PlannerMode::LinkedToSignal => {
            if let Some(id) = ui_state.active_signal_id {
                ui.colored_label(
                    colors::ACCENT_PRIMARY,
                    egui::RichText::new(format!("Linked to Signal #{}", id))
                        .strong()
                        .monospace(),
                );
                if ui.small_button("UNLINK").clicked() {
                    ui_state.active_signal_id = None;
                    ui_state.planner_mode = PlannerMode::ManualFromCrosshair;
                }
            } else {
                ui.label(
                    egui::RichText::new("Manual (from crosshair)")
                        .monospace()
                        .color(colors::TEXT_SECONDARY),
                );
            }
        }
        PlannerMode::ManualFromCrosshair => {
            ui.label(
                egui::RichText::new("Manual (from crosshair)")
                    .monospace()
                    .color(colors::TEXT_SECONDARY),
            );
            if ui_state.active_signal_id.is_some() && ui.small_button("LINK TO SELECTED").clicked()
            {
                ui_state.planner_mode = PlannerMode::LinkedToSignal;
            }
        }
    });

    ui.separator();

    let Some(plan) = plan else {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new("Select a signal or click chart to generate plan")
                    .color(colors::TEXT_SECONDARY)
                    .italics(),
            );
        });
        return;
    };

    // Direction badge.
    let dir_color = match plan.direction {
        SignalDirection::Long => colors::BULLISH,
        SignalDirection::Short => colors::BEARISH,
    };
    let dir_text = match plan.direction {
        SignalDirection::Long => "LONG",
        SignalDirection::Short => "SHORT",
    };

    ui.horizontal(|ui| {
        ui.colored_label(
            dir_color,
            egui::RichText::new(dir_text)
                .strong()
                .monospace()
                .size(14.0),
        );
        ui.label(
            egui::RichText::new(symbol)
                .monospace()
                .color(colors::TEXT_SECONDARY),
        );
    });

    ui.add_space(4.0);

    // Entry zone.
    egui::Frame::NONE
        .stroke(egui::Stroke::new(1.0, colors::BORDER))
        .inner_margin(egui::Margin::same(6))
        .rounding(4.0)
        .fill(colors::BG_PANEL)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new("ENTRY ZONE")
                    .monospace()
                    .size(10.0)
                    .color(colors::ACCENT_PRIMARY),
            );
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Ideal:")
                        .monospace()
                        .size(11.0)
                        .color(colors::TEXT_SECONDARY),
                );
                ui.label(
                    egui::RichText::new(format!("{:.2}", plan.entry_zone.ideal))
                        .monospace()
                        .size(11.0)
                        .color(colors::TEXT_PRIMARY),
                );
                ui.separator();
                ui.label(
                    egui::RichText::new("Worst:")
                        .monospace()
                        .size(11.0)
                        .color(colors::TEXT_SECONDARY),
                );
                ui.label(
                    egui::RichText::new(format!("{:.2}", plan.entry_zone.worst))
                        .monospace()
                        .size(11.0)
                        .color(colors::TEXT_PRIMARY),
                );
            });
            ui.label(
                egui::RichText::new(format!("Strategy: {}", plan.entry_zone.strategy))
                    .monospace()
                    .size(10.0)
                    .color(colors::TEXT_SECONDARY),
            );
        });

    ui.add_space(2.0);

    // Stop loss.
    egui::Frame::NONE
        .stroke(egui::Stroke::new(1.0, colors::BEARISH))
        .inner_margin(egui::Margin::same(6))
        .rounding(4.0)
        .fill(colors::BG_PANEL)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("STOP LOSS")
                        .monospace()
                        .size(10.0)
                        .color(colors::BEARISH),
                );
                ui.label(
                    egui::RichText::new(format!("{:.2}", plan.stop_loss.price))
                        .monospace()
                        .size(12.0)
                        .strong()
                        .color(colors::BEARISH),
                );
                ui.label(
                    egui::RichText::new(format!("({} ticks buffer)", plan.stop_loss.buffer_ticks))
                        .monospace()
                        .size(9.0)
                        .color(colors::TEXT_SECONDARY),
                );
            });
            ui.label(
                egui::RichText::new(&plan.stop_loss.reason)
                    .monospace()
                    .size(9.0)
                    .color(colors::TEXT_SECONDARY),
            );
        });

    ui.add_space(2.0);

    // Take profit levels.
    egui::Frame::NONE
        .stroke(egui::Stroke::new(1.0, colors::BULLISH))
        .inner_margin(egui::Margin::same(6))
        .rounding(4.0)
        .fill(colors::BG_PANEL)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("TP1")
                        .monospace()
                        .size(10.0)
                        .color(colors::BULLISH),
                );
                ui.label(
                    egui::RichText::new(format!("{:.2}", plan.take_profit_1))
                        .monospace()
                        .size(12.0)
                        .strong()
                        .color(colors::BULLISH),
                );
            });
            if let Some(tp2) = plan.take_profit_2 {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("TP2")
                            .monospace()
                            .size(10.0)
                            .color(colors::BULLISH),
                    );
                    ui.label(
                        egui::RichText::new(format!("{:.2}", tp2))
                            .monospace()
                            .size(12.0)
                            .color(colors::BULLISH),
                    );
                });
            }
        });

    ui.add_space(4.0);

    // R:R and trailing mode.
    ui.horizontal(|ui| {
        let rr_color = if plan.risk_reward > 2.0 {
            colors::BULLISH
        } else if plan.risk_reward >= 1.0 {
            colors::ACCENT_PRIMARY
        } else {
            colors::BEARISH
        };
        ui.label(
            egui::RichText::new("R:R")
                .monospace()
                .size(10.0)
                .color(colors::TEXT_SECONDARY),
        );
        ui.colored_label(
            rr_color,
            egui::RichText::new(format!("{:.2}", plan.risk_reward))
                .strong()
                .monospace()
                .size(14.0),
        );
        ui.separator();
        ui.label(
            egui::RichText::new(format!("Trail: {}", plan.trailing_mode))
                .monospace()
                .size(10.0)
                .color(colors::TEXT_SECONDARY),
        );
    });

    // Notes.
    if !plan.notes.is_empty() {
        ui.add_space(4.0);
        for note in &plan.notes {
            ui.label(
                egui::RichText::new(format!("  {}", note))
                    .monospace()
                    .size(9.0)
                    .color(colors::TEXT_SECONDARY),
            );
        }
    }

    ui.add_space(8.0);

    // Action buttons.
    ui.horizontal(|ui| {
        if ui.button(egui::RichText::new("COPY LEVELS").monospace().size(10.0)).clicked() {
            let text = format!(
                "Entry: {:.2} | SL: {:.2} | TP1: {:.2}{}",
                plan.entry_zone.ideal,
                plan.stop_loss.price,
                plan.take_profit_1,
                plan.take_profit_2
                    .map(|tp2| format!(" | TP2: {:.2}", tp2))
                    .unwrap_or_default(),
            );
            ui.output_mut(|o| o.copied_text = text);
        }
        if ui.button(egui::RichText::new("EXPORT NOTE").monospace().size(10.0)).clicked() {
            let text = format!(
                "{} {} @ {:.2}\nEntry: {:.2} ({})\nSL: {:.2} ({})\nTP1: {:.2}\nR:R: {:.2}\nTrail: {}",
                dir_text,
                symbol,
                plan.entry_zone.ideal,
                plan.entry_zone.ideal,
                plan.entry_zone.strategy,
                plan.stop_loss.price,
                plan.stop_loss.reason,
                plan.take_profit_1,
                plan.risk_reward,
                plan.trailing_mode,
            );
            ui.output_mut(|o| o.copied_text = text);
        }
    });
}
