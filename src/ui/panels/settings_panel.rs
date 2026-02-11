#![allow(dead_code)]

use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};

use crate::config::AppConfig;
use crate::theme::colors;
use crate::ui::chart::color_gradient::HeatmapColorScheme;

/// Panel-specific visual settings.
#[derive(Debug, Clone)]
pub struct PanelSettings {
    pub candle: CandleSettings,
    pub footprint: FootprintSettings,
    pub heatmap: HeatmapSettings,
    pub signal: SignalSettings,
}

impl Default for PanelSettings {
    fn default() -> Self {
        Self {
            candle: CandleSettings::default(),
            footprint: FootprintSettings::default(),
            heatmap: HeatmapSettings::default(),
            signal: SignalSettings::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CandleSettings {
    pub bullish_color: [f32; 3],
    pub bearish_color: [f32; 3],
    pub show_vwap: bool,
    pub show_key_levels: bool,
    pub show_signal_markers: bool,
}

impl Default for CandleSettings {
    fn default() -> Self {
        Self {
            bullish_color: [0.12, 0.63, 0.31],
            bearish_color: [0.78, 0.22, 0.22],
            show_vwap: true,
            show_key_levels: true,
            show_signal_markers: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FootprintSettings {
    pub cluster_ticks: u32,
    pub imbalance_ratio: f64,
    pub show_poc: bool,
    pub show_value_area: bool,
}

impl Default for FootprintSettings {
    fn default() -> Self {
        Self {
            cluster_ticks: 10,
            imbalance_ratio: 3.0,
            show_poc: true,
            show_value_area: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HeatmapSettings {
    pub color_scheme: HeatmapColorScheme,
    pub opacity: f32,
    pub depth_levels: usize,
    pub sweep_highlight: bool,
}

impl Default for HeatmapSettings {
    fn default() -> Self {
        Self {
            color_scheme: HeatmapColorScheme::CoolHot,
            opacity: 0.7,
            depth_levels: 50,
            sweep_highlight: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SignalSettings {
    pub enable_trend_pullback: bool,
    pub enable_va_edge: bool,
    pub enable_sweep_reclaim: bool,
    pub enable_breakout: bool,
    pub mean_reversion_threshold: u8,
    pub trend_ride_threshold: u8,
    pub chaos_threshold: u8,
}

impl Default for SignalSettings {
    fn default() -> Self {
        Self {
            enable_trend_pullback: true,
            enable_va_edge: true,
            enable_sweep_reclaim: true,
            enable_breakout: true,
            mean_reversion_threshold: 78,
            trend_ride_threshold: 75,
            chaos_threshold: 85,
        }
    }
}

// ─── Helper: Card-style section frame ────────────────────────────────

fn section_card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(colors::BG_ELEVATED)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(8.0))
        .stroke(Stroke::new(1.0, colors::BORDER_LIGHT))
        .show(ui, |ui| {
            add_contents(ui);
        });
}

/// Section header with title and optional reset button.
/// Returns true if the reset button was clicked.
fn section_header(ui: &mut egui::Ui, title: &str, id_salt: &str) -> bool {
    let mut reset_clicked = false;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .monospace()
                .size(colors::FONT_HEADER)
                .color(colors::ACCENT_PRIMARY)
                .strong(),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let reset_btn = egui::Button::new(
                RichText::new("RESET")
                    .monospace()
                    .size(colors::FONT_TINY)
                    .color(colors::TEXT_SECONDARY),
            )
            .fill(colors::BG_PANEL)
            .stroke(Stroke::new(1.0, colors::BORDER))
            .corner_radius(CornerRadius::same(3));

            if ui
                .add(reset_btn)
                .on_hover_text(format!("Reset {} to defaults", id_salt))
                .clicked()
            {
                reset_clicked = true;
            }
        });
    });

    ui.add_space(colors::ITEM_GAP);
    reset_clicked
}

/// Draw a small color swatch rectangle next to a label.
fn color_swatch(ui: &mut egui::Ui, rgb: [f32; 3]) {
    let size = egui::vec2(16.0, 16.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let color = egui::Color32::from_rgb(
        (rgb[0] * 255.0) as u8,
        (rgb[1] * 255.0) as u8,
        (rgb[2] * 255.0) as u8,
    );
    ui.painter()
        .rect_filled(rect, CornerRadius::same(3), color);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0, colors::BORDER), egui::StrokeKind::Outside);
}

/// Styled slider with value display label.
fn labeled_slider(ui: &mut egui::Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .monospace()
                .size(colors::FONT_BODY)
                .color(colors::TEXT_SECONDARY),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Value display badge
            ui.label(
                RichText::new(format!("{:.2}", *value))
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(colors::ACCENT_PRIMARY),
            );

            let slider = egui::Slider::new(value, range)
                .show_value(false)
                .trailing_fill(true);
            ui.add(slider);
        });
    });
}

/// Styled checkbox with consistent text styling.
fn styled_checkbox(ui: &mut egui::Ui, value: &mut bool, label: &str) {
    ui.horizontal(|ui| {
        ui.checkbox(value, "");
        ui.label(
            RichText::new(label)
                .monospace()
                .size(colors::FONT_BODY)
                .color(if *value {
                    colors::TEXT_PRIMARY
                } else {
                    colors::TEXT_SECONDARY
                }),
        );
    });
}

// ─── Main settings panel ─────────────────────────────────────────────

/// Render the settings panel.
pub fn show_settings_panel(
    ui: &mut egui::Ui,
    _config: &mut AppConfig,
    settings: &mut PanelSettings,
) {
    ui.spacing_mut().item_spacing.y = colors::ITEM_GAP;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // ── Candlestick Section ──────────────────────────────────
            show_candle_section(ui, &mut settings.candle);

            ui.add_space(colors::SECTION_GAP);

            // ── Footprint Section ────────────────────────────────────
            show_footprint_section(ui, &mut settings.footprint);

            ui.add_space(colors::SECTION_GAP);

            // ── Heatmap Section ──────────────────────────────────────
            show_heatmap_section(ui, &mut settings.heatmap);

            ui.add_space(colors::SECTION_GAP);

            // ── Signals Section ──────────────────────────────────────
            show_signal_section(ui, &mut settings.signal);

            ui.add_space(colors::SECTION_GAP);
        });
}

// ─── Candlestick Settings ────────────────────────────────────────────

fn show_candle_section(ui: &mut egui::Ui, candle: &mut CandleSettings) {
    section_card(ui, |ui| {
        if section_header(ui, "CANDLESTICK", "candle") {
            *candle = CandleSettings::default();
        }

        // Bullish color with swatch
        ui.horizontal(|ui| {
            color_swatch(ui, candle.bullish_color);
            ui.add_space(4.0);
            ui.label(
                RichText::new("Bullish")
                    .monospace()
                    .size(colors::FONT_BODY)
                    .color(colors::TEXT_SECONDARY),
            );
            ui.add_space(8.0);

            let mut color = egui::Color32::from_rgb(
                (candle.bullish_color[0] * 255.0) as u8,
                (candle.bullish_color[1] * 255.0) as u8,
                (candle.bullish_color[2] * 255.0) as u8,
            );
            if ui.color_edit_button_srgba(&mut color).changed() {
                candle.bullish_color = [
                    color.r() as f32 / 255.0,
                    color.g() as f32 / 255.0,
                    color.b() as f32 / 255.0,
                ];
            }
        });

        ui.add_space(colors::ITEM_GAP);

        // Bearish color with swatch
        ui.horizontal(|ui| {
            color_swatch(ui, candle.bearish_color);
            ui.add_space(4.0);
            ui.label(
                RichText::new("Bearish")
                    .monospace()
                    .size(colors::FONT_BODY)
                    .color(colors::TEXT_SECONDARY),
            );
            ui.add_space(8.0);

            let mut color = egui::Color32::from_rgb(
                (candle.bearish_color[0] * 255.0) as u8,
                (candle.bearish_color[1] * 255.0) as u8,
                (candle.bearish_color[2] * 255.0) as u8,
            );
            if ui.color_edit_button_srgba(&mut color).changed() {
                candle.bearish_color = [
                    color.r() as f32 / 255.0,
                    color.g() as f32 / 255.0,
                    color.b() as f32 / 255.0,
                ];
            }
        });

        ui.add_space(colors::SECTION_GAP);

        // Overlay toggles
        styled_checkbox(ui, &mut candle.show_vwap, "Show VWAP");
        styled_checkbox(ui, &mut candle.show_key_levels, "Show Key Levels");
        styled_checkbox(ui, &mut candle.show_signal_markers, "Show Signal Markers");
    });
}

// ─── Footprint Settings ──────────────────────────────────────────────

fn show_footprint_section(ui: &mut egui::Ui, footprint: &mut FootprintSettings) {
    section_card(ui, |ui| {
        if section_header(ui, "FOOTPRINT", "footprint") {
            *footprint = FootprintSettings::default();
        }

        // Cluster ticks
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Cluster ticks")
                    .monospace()
                    .size(colors::FONT_BODY)
                    .color(colors::TEXT_SECONDARY),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{}", footprint.cluster_ticks))
                        .monospace()
                        .size(colors::FONT_SMALL)
                        .color(colors::ACCENT_PRIMARY),
                );

                ui.add(
                    egui::DragValue::new(&mut footprint.cluster_ticks)
                        .range(1..=100)
                        .speed(1),
                );
            });
        });

        ui.add_space(colors::ITEM_GAP);

        // Imbalance ratio
        {
            let mut ratio_f32 = footprint.imbalance_ratio as f32;
            labeled_slider(ui, "Imbalance ratio", &mut ratio_f32, 1.0..=10.0);
            footprint.imbalance_ratio = ratio_f32 as f64;
        }

        ui.add_space(colors::SECTION_GAP);

        // Toggles
        styled_checkbox(ui, &mut footprint.show_poc, "Show POC");
        styled_checkbox(ui, &mut footprint.show_value_area, "Show Value Area");
    });
}

// ─── Heatmap Settings ────────────────────────────────────────────────

fn show_heatmap_section(ui: &mut egui::Ui, heatmap: &mut HeatmapSettings) {
    section_card(ui, |ui| {
        if section_header(ui, "HEATMAP", "heatmap") {
            *heatmap = HeatmapSettings::default();
        }

        // Color scheme combo
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Color scheme")
                    .monospace()
                    .size(colors::FONT_BODY)
                    .color(colors::TEXT_SECONDARY),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("heatmap_scheme")
                    .selected_text(
                        RichText::new(match heatmap.color_scheme {
                            HeatmapColorScheme::CoolHot => "Cool-Hot",
                            HeatmapColorScheme::Mono => "Mono Orange",
                            HeatmapColorScheme::Traffic => "Traffic",
                        })
                        .monospace()
                        .size(colors::FONT_BODY),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut heatmap.color_scheme,
                            HeatmapColorScheme::CoolHot,
                            RichText::new("Cool-Hot").monospace(),
                        );
                        ui.selectable_value(
                            &mut heatmap.color_scheme,
                            HeatmapColorScheme::Mono,
                            RichText::new("Mono Orange").monospace(),
                        );
                        ui.selectable_value(
                            &mut heatmap.color_scheme,
                            HeatmapColorScheme::Traffic,
                            RichText::new("Traffic").monospace(),
                        );
                    });
            });
        });

        ui.add_space(colors::ITEM_GAP);

        // Opacity slider
        labeled_slider(ui, "Opacity", &mut heatmap.opacity, 0.1..=1.0);

        ui.add_space(colors::ITEM_GAP);

        // Depth levels
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Depth levels")
                    .monospace()
                    .size(colors::FONT_BODY)
                    .color(colors::TEXT_SECONDARY),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{}", heatmap.depth_levels))
                        .monospace()
                        .size(colors::FONT_SMALL)
                        .color(colors::ACCENT_PRIMARY),
                );

                let mut depth = heatmap.depth_levels as i32;
                if ui
                    .add(egui::DragValue::new(&mut depth).range(10..=200).speed(1))
                    .changed()
                {
                    heatmap.depth_levels = depth as usize;
                }
            });
        });

        ui.add_space(colors::SECTION_GAP);

        // Toggles
        styled_checkbox(ui, &mut heatmap.sweep_highlight, "Sweep Highlight");
    });
}

// ─── Signal Settings ─────────────────────────────────────────────────

fn show_signal_section(ui: &mut egui::Ui, signal: &mut SignalSettings) {
    section_card(ui, |ui| {
        if section_header(ui, "SIGNALS", "signals") {
            *signal = SignalSettings::default();
        }

        // Signal type toggles
        ui.label(
            RichText::new("ENABLED SIGNALS")
                .monospace()
                .size(colors::FONT_SMALL)
                .color(colors::TEXT_DISABLED),
        );
        ui.add_space(colors::ITEM_GAP);

        styled_checkbox(ui, &mut signal.enable_trend_pullback, "Trend Pullback");
        styled_checkbox(ui, &mut signal.enable_va_edge, "VA Edge Reversal");
        styled_checkbox(ui, &mut signal.enable_sweep_reclaim, "Sweep Reclaim");
        styled_checkbox(ui, &mut signal.enable_breakout, "Breakout Accept");

        ui.add_space(colors::SECTION_GAP);

        // Threshold section
        ui.label(
            RichText::new("SCORE THRESHOLDS")
                .monospace()
                .size(colors::FONT_SMALL)
                .color(colors::TEXT_DISABLED),
        );
        ui.add_space(colors::ITEM_GAP);

        // Mean Reversion threshold
        show_threshold_slider(
            ui,
            "Mean Reversion",
            &mut signal.mean_reversion_threshold,
            "mr_thresh",
        );

        ui.add_space(colors::ITEM_GAP);

        // Trend Ride threshold
        show_threshold_slider(
            ui,
            "Trend Ride",
            &mut signal.trend_ride_threshold,
            "tr_thresh",
        );

        ui.add_space(colors::ITEM_GAP);

        // Chaos threshold
        show_threshold_slider(
            ui,
            "Chaos",
            &mut signal.chaos_threshold,
            "ch_thresh",
        );
    });
}

fn show_threshold_slider(ui: &mut egui::Ui, label: &str, value: &mut u8, _id_salt: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(label)
                .monospace()
                .size(colors::FONT_BODY)
                .color(colors::TEXT_SECONDARY),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Value badge
            let badge_color = if *value >= 85 {
                colors::DANGER
            } else if *value >= 78 {
                colors::WARNING
            } else {
                colors::ACCENT_SECONDARY
            };

            ui.label(
                RichText::new(format!("{}", *value))
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(badge_color)
                    .strong(),
            );

            let mut v = *value as i32;
            if ui
                .add(
                    egui::Slider::new(&mut v, 50..=100)
                        .show_value(false)
                        .trailing_fill(true),
                )
                .changed()
            {
                *value = v as u8;
            }
        });
    });
}
