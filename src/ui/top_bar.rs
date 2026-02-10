#![allow(dead_code)]

use eframe::egui;

use crate::config::Timeframe;
use crate::theme::colors;

use super::state::{LayoutPreset, UIState};

/// Quality level for the data feed indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityLevel {
    Good,
    Degraded,
    Bad,
}

/// All information the top bar needs to render, decoupled from engine internals.
pub struct TopBarInfo {
    pub symbol: String,
    pub bar_type_label: String,
    pub fps: f32,
    pub latency_ms: i64,
    pub quality: QualityLevel,
    pub is_live: bool,
    pub spread: Option<f64>,
}

impl Default for TopBarInfo {
    fn default() -> Self {
        Self {
            symbol: "BTCUSDT".into(),
            bar_type_label: "TIME".into(),
            fps: 60.0,
            latency_ms: 0,
            quality: QualityLevel::Good,
            is_live: true,
            spread: None,
        }
    }
}

/// Render the top bar. Returns `Some(preset)` if the user clicked a layout button
/// that differs from the current layout, signalling the caller to rebuild the dock.
pub fn show_top_bar(
    ui: &mut egui::Ui,
    state: &mut UIState,
    info: &TopBarInfo,
) -> Option<LayoutPreset> {
    let mut new_layout: Option<LayoutPreset> = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;

        // Title
        ui.colored_label(
            colors::ACCENT_PRIMARY,
            egui::RichText::new("MIDAS").strong(),
        );
        ui.separator();

        // Symbol
        ui.colored_label(
            colors::TEXT_PRIMARY,
            egui::RichText::new(&info.symbol).monospace(),
        );
        ui.separator();

        // Bar type
        ui.colored_label(
            colors::TEXT_SECONDARY,
            egui::RichText::new(&info.bar_type_label).monospace(),
        );

        // Timeframe selector (ComboBox)
        let tf_label = format!("{}", state.active_timeframe);
        egui::ComboBox::from_id_salt("tf_selector")
            .selected_text(egui::RichText::new(&tf_label).monospace())
            .width(50.0)
            .show_ui(ui, |ui| {
                for tf in Timeframe::ALL_DISPLAY {
                    let label = format!("{tf}");
                    ui.selectable_value(
                        &mut state.active_timeframe,
                        tf,
                        egui::RichText::new(label).monospace(),
                    );
                }
            });

        // Spread if available
        if let Some(spread) = info.spread {
            ui.separator();
            ui.colored_label(
                colors::TEXT_SECONDARY,
                egui::RichText::new(format!("Spd: {spread:.2}"))
                    .monospace()
                    .small(),
            );
        }

        // Right-aligned section
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // FPS
            ui.colored_label(
                colors::TEXT_SECONDARY,
                egui::RichText::new(format!("{:.0} FPS", info.fps))
                    .monospace()
                    .small(),
            );

            ui.separator();

            // Latency
            ui.colored_label(
                colors::TEXT_SECONDARY,
                egui::RichText::new(format!("{}ms", info.latency_ms))
                    .monospace()
                    .small(),
            );

            ui.separator();

            // Quality badge
            let (q_color, q_label) = match info.quality {
                QualityLevel::Good => (colors::QUALITY_GOOD, "Q:GOOD"),
                QualityLevel::Degraded => (colors::QUALITY_DEGRADED, "Q:DEGRADED"),
                QualityLevel::Bad => (colors::QUALITY_BAD, "Q:BAD"),
            };
            ui.colored_label(q_color, egui::RichText::new(q_label).small());

            ui.separator();

            // LIVE / REPLAY badge
            let (badge_color, badge_text) = if info.is_live {
                (colors::BADGE_LIVE, "LIVE")
            } else {
                (colors::BADGE_REPLAY, "REPLAY")
            };
            ui.colored_label(
                badge_color,
                egui::RichText::new(badge_text).small().strong(),
            );

            ui.separator();

            // Layout preset buttons
            for preset in [
                LayoutPreset::DeepDive,
                LayoutPreset::Trading,
                LayoutPreset::Simple,
            ] {
                let is_active = state.active_layout == preset;
                let label = egui::RichText::new(preset.label()).small();

                let btn = if is_active {
                    egui::Button::new(label.color(colors::BG_BASE)).fill(colors::ACCENT_PRIMARY)
                } else {
                    egui::Button::new(label.color(colors::TEXT_SECONDARY)).fill(colors::BG_ELEVATED)
                };

                if ui.add(btn).clicked() && !is_active {
                    new_layout = Some(preset);
                }
            }
        });
    });

    new_layout
}
