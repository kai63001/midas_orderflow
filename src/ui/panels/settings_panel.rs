#![allow(dead_code)]

use eframe::egui;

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

/// Render the settings panel.
pub fn show_settings_panel(
    ui: &mut egui::Ui,
    _config: &mut AppConfig,
    settings: &mut PanelSettings,
) {
    ui.spacing_mut().item_spacing.y = 6.0;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Candlestick settings.
            egui::CollapsingHeader::new(
                egui::RichText::new("Candlestick")
                    .monospace()
                    .color(colors::ACCENT_PRIMARY),
            )
            .default_open(true)
            .show(ui, |ui| {
                ui.checkbox(&mut settings.candle.show_vwap, "Show VWAP");
                ui.checkbox(&mut settings.candle.show_key_levels, "Show Key Levels");
                ui.checkbox(
                    &mut settings.candle.show_signal_markers,
                    "Show Signal Markers",
                );
            });

            ui.separator();

            // Footprint settings.
            egui::CollapsingHeader::new(
                egui::RichText::new("Footprint")
                    .monospace()
                    .color(colors::ACCENT_PRIMARY),
            )
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Cluster ticks:");
                    ui.add(
                        egui::DragValue::new(&mut settings.footprint.cluster_ticks).range(1..=100),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Imbalance ratio:");
                    let mut ratio_f32 = settings.footprint.imbalance_ratio as f32;
                    ui.add(
                        egui::DragValue::new(&mut ratio_f32)
                            .range(1.0..=10.0)
                            .speed(0.1),
                    );
                    settings.footprint.imbalance_ratio = ratio_f32 as f64;
                });
                ui.checkbox(&mut settings.footprint.show_poc, "Show POC");
                ui.checkbox(&mut settings.footprint.show_value_area, "Show Value Area");
            });

            ui.separator();

            // Heatmap settings.
            egui::CollapsingHeader::new(
                egui::RichText::new("Heatmap")
                    .monospace()
                    .color(colors::ACCENT_PRIMARY),
            )
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Color scheme:");
                    egui::ComboBox::from_id_salt("heatmap_scheme")
                        .selected_text(match settings.heatmap.color_scheme {
                            HeatmapColorScheme::CoolHot => "Cool-Hot",
                            HeatmapColorScheme::Mono => "Mono Orange",
                            HeatmapColorScheme::Traffic => "Traffic",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut settings.heatmap.color_scheme,
                                HeatmapColorScheme::CoolHot,
                                "Cool-Hot",
                            );
                            ui.selectable_value(
                                &mut settings.heatmap.color_scheme,
                                HeatmapColorScheme::Mono,
                                "Mono Orange",
                            );
                            ui.selectable_value(
                                &mut settings.heatmap.color_scheme,
                                HeatmapColorScheme::Traffic,
                                "Traffic",
                            );
                        });
                });
                ui.horizontal(|ui| {
                    ui.label("Opacity:");
                    ui.add(egui::Slider::new(&mut settings.heatmap.opacity, 0.1..=1.0));
                });
                ui.checkbox(&mut settings.heatmap.sweep_highlight, "Sweep Highlight");
            });

            ui.separator();

            // Signal settings.
            egui::CollapsingHeader::new(
                egui::RichText::new("Signals")
                    .monospace()
                    .color(colors::ACCENT_PRIMARY),
            )
            .default_open(false)
            .show(ui, |ui| {
                ui.checkbox(&mut settings.signal.enable_trend_pullback, "Trend Pullback");
                ui.checkbox(&mut settings.signal.enable_va_edge, "VA Edge Reversal");
                ui.checkbox(&mut settings.signal.enable_sweep_reclaim, "Sweep Reclaim");
                ui.checkbox(&mut settings.signal.enable_breakout, "Breakout Accept");
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Mean Reversion threshold:");
                    let mut v = settings.signal.mean_reversion_threshold as i32;
                    ui.add(egui::DragValue::new(&mut v).range(50..=100));
                    settings.signal.mean_reversion_threshold = v as u8;
                });
                ui.horizontal(|ui| {
                    ui.label("Trend Ride threshold:");
                    let mut v = settings.signal.trend_ride_threshold as i32;
                    ui.add(egui::DragValue::new(&mut v).range(50..=100));
                    settings.signal.trend_ride_threshold = v as u8;
                });
                ui.horizontal(|ui| {
                    ui.label("Chaos threshold:");
                    let mut v = settings.signal.chaos_threshold as i32;
                    ui.add(egui::DragValue::new(&mut v).range(50..=100));
                    settings.signal.chaos_threshold = v as u8;
                });
            });
        });
}
