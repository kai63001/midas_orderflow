#![allow(dead_code)]

use eframe::egui::{self, CornerRadius, RichText, Stroke};

use crate::planner::suggestions::TradePlan;
use crate::signals::signal_types::SignalDirection;
use crate::theme::colors;
use crate::theme::widgets;
use crate::ui::state::{PlannerMode, UIState};

/// Compute a color for R:R values on a gradient: red (<1) -> orange (1-2) -> green (>2).
fn rr_color(rr: f64) -> egui::Color32 {
    if rr >= 2.5 {
        colors::BULLISH
    } else if rr >= 1.5 {
        // Lerp from orange to green between 1.5 and 2.5
        let t = ((rr - 1.5) / 1.0).clamp(0.0, 1.0) as f32;
        egui::Color32::from_rgb(
            (245.0 - 195.0 * t) as u8,
            (145.0 + 50.0 * t) as u8,
            (50.0 + 70.0 * t) as u8,
        )
    } else if rr >= 1.0 {
        colors::ACCENT_PRIMARY
    } else {
        colors::BEARISH
    }
}

/// Render the trade planner panel (analysis-only, non-execution).
pub fn show_planner_panel(
    ui: &mut egui::Ui,
    plan: Option<&TradePlan>,
    ui_state: &mut UIState,
    symbol: &str,
) {
    ui.spacing_mut().item_spacing.y = 3.0;

    // --- Mode header ---
    ui.horizontal(|ui| match ui_state.planner_mode {
        PlannerMode::LinkedToSignal => {
            if let Some(id) = ui_state.active_signal_id {
                ui.colored_label(
                    colors::ACCENT_PRIMARY,
                    RichText::new(format!("Linked to Signal #{}", id))
                        .strong()
                        .monospace()
                        .size(colors::FONT_BODY),
                );
                if ui.small_button("UNLINK").clicked() {
                    ui_state.active_signal_id = None;
                    ui_state.planner_mode = PlannerMode::ManualFromCrosshair;
                }
            } else {
                ui.label(
                    RichText::new("Manual (from crosshair)")
                        .monospace()
                        .size(colors::FONT_BODY)
                        .color(colors::TEXT_SECONDARY),
                );
            }
        }
        PlannerMode::ManualFromCrosshair => {
            ui.label(
                RichText::new("Manual (from crosshair)")
                    .monospace()
                    .size(colors::FONT_BODY)
                    .color(colors::TEXT_SECONDARY),
            );
            if ui_state.active_signal_id.is_some()
                && ui.small_button("LINK TO SELECTED").clicked()
            {
                ui_state.planner_mode = PlannerMode::LinkedToSignal;
            }
        }
    });

    ui.separator();

    // --- Empty state ---
    let Some(plan) = plan else {
        ui.add_space(20.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("No active plan")
                    .monospace()
                    .size(colors::FONT_HEADER)
                    .color(colors::TEXT_SECONDARY),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Select a signal or click chart to generate plan")
                    .size(colors::FONT_SMALL)
                    .color(colors::TEXT_DISABLED)
                    .italics(),
            );
        });
        return;
    };

    // --- Direction badge + symbol ---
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
            RichText::new(dir_text)
                .strong()
                .monospace()
                .size(14.0),
        );
        ui.label(
            RichText::new(symbol)
                .monospace()
                .size(colors::FONT_BODY)
                .color(colors::TEXT_SECONDARY),
        );
    });

    ui.add_space(2.0);

    // --- R:R display (prominent, centered) ---
    let rr = plan.risk_reward;
    let rr_col = rr_color(rr);

    widgets::card_frame(rr_col).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("RISK : REWARD")
                    .monospace()
                    .size(colors::FONT_TINY)
                    .color(colors::TEXT_SECONDARY),
            );
            ui.label(
                RichText::new(format!("{:.2}R", rr))
                    .monospace()
                    .size(18.0)
                    .strong()
                    .color(rr_col),
            );

            // --- Risk/reward proportional bar ---
            let risk = (plan.entry_zone.ideal - plan.stop_loss.price).abs();
            let reward = (plan.take_profit_1 - plan.entry_zone.ideal).abs();
            let total = risk + reward;
            if total > 0.0 {
                let bar_width = ui.available_width().min(220.0);
                let bar_height = 10.0;
                let reward_frac = (reward / total) as f32;
                let risk_frac = (risk / total) as f32;
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(bar_width, bar_height),
                    egui::Sense::hover(),
                );
                let painter = ui.painter();
                // Background
                painter.rect_filled(
                    rect,
                    CornerRadius::same(bar_height as u8 / 2),
                    colors::BG_BASE,
                );
                // Green (reward) portion on the left
                let reward_rect = egui::Rect::from_min_size(
                    rect.min,
                    egui::vec2(rect.width() * reward_frac, rect.height()),
                );
                painter.rect_filled(
                    reward_rect,
                    CornerRadius {
                        nw: bar_height as u8 / 2,
                        sw: bar_height as u8 / 2,
                        ne: 0,
                        se: 0,
                    },
                    colors::BULLISH,
                );
                // Red (risk) portion on the right
                let risk_rect = egui::Rect::from_min_max(
                    egui::pos2(rect.min.x + rect.width() * reward_frac, rect.min.y),
                    rect.max,
                );
                painter.rect_filled(
                    risk_rect,
                    CornerRadius {
                        nw: 0,
                        sw: 0,
                        ne: bar_height as u8 / 2,
                        se: bar_height as u8 / 2,
                    },
                    colors::BEARISH,
                );
                // Labels on bar
                if reward_rect.width() > 30.0 {
                    painter.text(
                        reward_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{:.0}%", reward_frac * 100.0),
                        egui::FontId::monospace(8.0),
                        colors::TEXT_PRIMARY,
                    );
                }
                if risk_rect.width() > 30.0 {
                    painter.text(
                        risk_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{:.0}%", risk_frac * 100.0),
                        egui::FontId::monospace(8.0),
                        colors::TEXT_PRIMARY,
                    );
                }
            }

            ui.add_space(2.0);
            ui.label(
                RichText::new(format!("Trail: {}", plan.trailing_mode))
                    .monospace()
                    .size(colors::FONT_TINY)
                    .color(colors::TEXT_SECONDARY),
            );
        });
    });

    ui.add_space(2.0);

    // --- Entry zone card ---
    widgets::card_frame(colors::ACCENT_PRIMARY).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("ENTRY ZONE")
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(colors::ACCENT_PRIMARY)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{}", plan.entry_zone.strategy))
                        .monospace()
                        .size(colors::FONT_TINY)
                        .color(colors::TEXT_SECONDARY),
                );
            });
        });
        ui.add_space(2.0);

        // Price range display
        let low = plan.entry_zone.ideal.min(plan.entry_zone.worst);
        let high = plan.entry_zone.ideal.max(plan.entry_zone.worst);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{:.2}", low))
                    .monospace()
                    .size(13.0)
                    .strong()
                    .color(colors::TEXT_PRIMARY),
            );
            ui.label(
                RichText::new("  —  ")
                    .monospace()
                    .size(13.0)
                    .color(colors::TEXT_SECONDARY),
            );
            ui.label(
                RichText::new(format!("{:.2}", high))
                    .monospace()
                    .size(13.0)
                    .strong()
                    .color(colors::TEXT_PRIMARY),
            );
        });

        ui.add_space(1.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Ideal:")
                    .monospace()
                    .size(colors::FONT_TINY)
                    .color(colors::TEXT_SECONDARY),
            );
            ui.label(
                RichText::new(format!("{:.2}", plan.entry_zone.ideal))
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(colors::ACCENT_PRIMARY),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new("Worst:")
                    .monospace()
                    .size(colors::FONT_TINY)
                    .color(colors::TEXT_SECONDARY),
            );
            ui.label(
                RichText::new(format!("{:.2}", plan.entry_zone.worst))
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(colors::TEXT_SECONDARY),
            );
        });
    });

    ui.add_space(2.0);

    // --- Stop loss card ---
    widgets::card_frame(colors::BEARISH).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("STOP LOSS")
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(colors::BEARISH)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{:.2}", plan.stop_loss.price))
                        .monospace()
                        .size(13.0)
                        .strong()
                        .color(colors::BEARISH),
                );
            });
        });
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{} ticks buffer", plan.stop_loss.buffer_ticks))
                    .monospace()
                    .size(colors::FONT_TINY)
                    .color(colors::TEXT_SECONDARY),
            );
            ui.label(
                RichText::new(format!("  {}", plan.stop_loss.reason))
                    .monospace()
                    .size(colors::FONT_TINY)
                    .color(colors::TEXT_SECONDARY),
            );
        });
    });

    ui.add_space(2.0);

    // --- Take profit card ---
    widgets::card_frame(colors::BULLISH).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("TP1")
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(colors::BULLISH)
                    .strong(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{:.2}", plan.take_profit_1))
                        .monospace()
                        .size(13.0)
                        .strong()
                        .color(colors::BULLISH),
                );
            });
        });
        if let Some(tp2) = plan.take_profit_2 {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("TP2")
                        .monospace()
                        .size(colors::FONT_SMALL)
                        .color(colors::BULLISH),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.2}", tp2))
                            .monospace()
                            .size(13.0)
                            .color(colors::BULLISH),
                    );
                });
            });
        }
    });

    // --- Notes ---
    if !plan.notes.is_empty() {
        ui.add_space(3.0);
        for note in &plan.notes {
            ui.label(
                RichText::new(format!("  {}", note))
                    .monospace()
                    .size(colors::FONT_TINY)
                    .color(colors::TEXT_SECONDARY),
            );
        }
    }

    ui.add_space(6.0);

    // --- Action buttons ---
    ui.horizontal(|ui| {
        if ui
            .button(RichText::new("COPY LEVELS").monospace().size(colors::FONT_SMALL))
            .clicked()
        {
            let text = format!(
                "Entry: {:.2} | SL: {:.2} | TP1: {:.2}{}",
                plan.entry_zone.ideal,
                plan.stop_loss.price,
                plan.take_profit_1,
                plan.take_profit_2
                    .map(|tp2| format!(" | TP2: {:.2}", tp2))
                    .unwrap_or_default(),
            );
            ui.ctx().copy_text(text);
        }

        if ui
            .button(RichText::new("SAVE TEMPLATE").monospace().size(colors::FONT_SMALL))
            .clicked()
        {
            let tp2_json = match plan.take_profit_2 {
                Some(tp2) => format!("{:.2}", tp2),
                None => "null".to_string(),
            };
            let json = format!(
                concat!(
                    "{{\n",
                    "  \"symbol\": \"{}\",\n",
                    "  \"direction\": \"{}\",\n",
                    "  \"entry_zone\": {{ \"ideal\": {:.2}, \"worst\": {:.2}, \"strategy\": \"{}\" }},\n",
                    "  \"stop_loss\": {{ \"price\": {:.2}, \"buffer_ticks\": {}, \"reason\": \"{}\" }},\n",
                    "  \"take_profit_1\": {:.2},\n",
                    "  \"take_profit_2\": {},\n",
                    "  \"risk_reward\": {:.2},\n",
                    "  \"trailing_mode\": \"{}\"\n",
                    "}}"
                ),
                symbol,
                dir_text,
                plan.entry_zone.ideal,
                plan.entry_zone.worst,
                plan.entry_zone.strategy,
                plan.stop_loss.price,
                plan.stop_loss.buffer_ticks,
                plan.stop_loss.reason,
                plan.take_profit_1,
                tp2_json,
                plan.risk_reward,
                plan.trailing_mode,
            );
            ui.ctx().copy_text(json);
        }

        if ui
            .button(RichText::new("EXPORT NOTE").monospace().size(colors::FONT_SMALL))
            .clicked()
        {
            let text = format!(
                "{} {} @ {:.2}\nEntry: {:.2} ({})\nSL: {:.2} ({})\nTP1: {:.2}{}\nR:R: {:.2}\nTrail: {}",
                dir_text,
                symbol,
                plan.entry_zone.ideal,
                plan.entry_zone.ideal,
                plan.entry_zone.strategy,
                plan.stop_loss.price,
                plan.stop_loss.reason,
                plan.take_profit_1,
                plan.take_profit_2
                    .map(|tp2| format!("\nTP2: {:.2}", tp2))
                    .unwrap_or_default(),
                plan.risk_reward,
                plan.trailing_mode,
            );
            ui.ctx().copy_text(text);
        }
    });
}
