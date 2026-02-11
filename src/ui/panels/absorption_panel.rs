#![allow(dead_code)]

use eframe::egui;

use crate::engine::footprint::FootprintBar;
use crate::theme::colors;

/// An absorption cluster detected from footprint data.
#[derive(Debug, Clone)]
pub struct AbsorptionCluster {
    pub price: f64,
    pub tick_index: i64,
    pub total_volume: f64,
    pub delta: f64,
    pub bar_count: u32,
    pub strength: f64,
    pub start_ts: i64,
    pub end_ts: i64,
}

/// Detect absorption clusters from footprint bars.
pub fn detect_absorption(
    footprint_bars: &[FootprintBar],
    min_volume: f64,
) -> Vec<AbsorptionCluster> {
    let mut clusters: Vec<AbsorptionCluster> = Vec::new();

    if footprint_bars.len() < 2 {
        return clusters;
    }

    // Collect all levels across bars and look for high volume + low delta.
    use std::collections::HashMap;
    let mut level_accum: HashMap<i64, (f64, f64, u32, i64, i64)> = HashMap::new(); // tick -> (vol, delta, count, start, end)

    for bar in footprint_bars {
        for (&tick, level) in &bar.levels {
            let total = level.total();
            let delta = level.delta();
            let entry = level_accum
                .entry(tick)
                .or_insert((0.0, 0.0, 0, bar.start_ts, bar.end_ts));
            entry.0 += total;
            entry.1 += delta;
            entry.2 += 1;
            if bar.start_ts < entry.3 {
                entry.3 = bar.start_ts;
            }
            if bar.end_ts > entry.4 {
                entry.4 = bar.end_ts;
            }
        }
    }

    for (&tick, &(vol, delta, count, start, end)) in &level_accum {
        // Absorption: high volume but low delta (buyers and sellers balanced).
        if vol < min_volume || count < 2 {
            continue;
        }
        let delta_ratio = if vol > 0.0 { delta.abs() / vol } else { 1.0 };
        if delta_ratio > 0.3 {
            continue; // Not absorption — delta is directional.
        }

        let vol_score = (vol / min_volume).min(4.0) * 25.0;
        let persist_score = (count as f64).min(5.0) * 6.0;
        let divergence_score = (1.0 - delta_ratio) * 30.0;
        let strength = (vol_score + persist_score + divergence_score).min(100.0);

        let price = tick as f64 * footprint_bars[0].cluster_size;

        clusters.push(AbsorptionCluster {
            price,
            tick_index: tick,
            total_volume: vol,
            delta,
            bar_count: count,
            strength,
            start_ts: start,
            end_ts: end,
        });
    }

    clusters.sort_by(|a, b| {
        b.strength
            .partial_cmp(&a.strength)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    clusters.truncate(50);
    clusters
}

/// Render the absorption lab panel.
pub fn show_absorption_panel(ui: &mut egui::Ui, footprint_bars: &[FootprintBar]) {
    ui.spacing_mut().item_spacing.y = 4.0;

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("ABSORPTION LAB")
                .monospace()
                .size(10.0)
                .color(colors::ACCENT_PRIMARY),
        );
    });

    ui.separator();

    let clusters = detect_absorption(footprint_bars, 5.0);

    if clusters.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new("No absorption patterns detected")
                    .color(colors::TEXT_SECONDARY)
                    .italics(),
            );
        });
        return;
    }

    // Table header.
    ui.horizontal(|ui| {
        let w = ui.available_width();
        ui.allocate_ui(egui::vec2(w * 0.2, 14.0), |ui| {
            ui.label(
                egui::RichText::new("Price")
                    .monospace()
                    .size(9.0)
                    .color(colors::TEXT_SECONDARY),
            );
        });
        ui.allocate_ui(egui::vec2(w * 0.2, 14.0), |ui| {
            ui.label(
                egui::RichText::new("Volume")
                    .monospace()
                    .size(9.0)
                    .color(colors::TEXT_SECONDARY),
            );
        });
        ui.allocate_ui(egui::vec2(w * 0.15, 14.0), |ui| {
            ui.label(
                egui::RichText::new("Delta")
                    .monospace()
                    .size(9.0)
                    .color(colors::TEXT_SECONDARY),
            );
        });
        ui.allocate_ui(egui::vec2(w * 0.15, 14.0), |ui| {
            ui.label(
                egui::RichText::new("Bars")
                    .monospace()
                    .size(9.0)
                    .color(colors::TEXT_SECONDARY),
            );
        });
        ui.allocate_ui(egui::vec2(w * 0.2, 14.0), |ui| {
            ui.label(
                egui::RichText::new("Strength")
                    .monospace()
                    .size(9.0)
                    .color(colors::TEXT_SECONDARY),
            );
        });
    });

    ui.separator();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for cluster in &clusters {
                ui.horizontal(|ui| {
                    let w = ui.available_width();
                    ui.allocate_ui(egui::vec2(w * 0.2, 14.0), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{:.2}", cluster.price))
                                .monospace()
                                .size(10.0)
                                .color(colors::TEXT_PRIMARY),
                        );
                    });
                    ui.allocate_ui(egui::vec2(w * 0.2, 14.0), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{:.1}", cluster.total_volume))
                                .monospace()
                                .size(10.0)
                                .color(colors::TEXT_PRIMARY),
                        );
                    });
                    ui.allocate_ui(egui::vec2(w * 0.15, 14.0), |ui| {
                        let d_color = if cluster.delta > 0.0 {
                            colors::BULLISH
                        } else {
                            colors::BEARISH
                        };
                        ui.colored_label(
                            d_color,
                            egui::RichText::new(format!("{:.1}", cluster.delta))
                                .monospace()
                                .size(10.0),
                        );
                    });
                    ui.allocate_ui(egui::vec2(w * 0.15, 14.0), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{}", cluster.bar_count))
                                .monospace()
                                .size(10.0)
                                .color(colors::TEXT_PRIMARY),
                        );
                    });
                    ui.allocate_ui(egui::vec2(w * 0.2, 14.0), |ui| {
                        let s_color = if cluster.strength > 70.0 {
                            colors::BULLISH
                        } else if cluster.strength > 40.0 {
                            colors::ACCENT_PRIMARY
                        } else {
                            colors::TEXT_SECONDARY
                        };
                        ui.colored_label(
                            s_color,
                            egui::RichText::new(format!("{:.0}", cluster.strength))
                                .strong()
                                .monospace()
                                .size(10.0),
                        );
                    });
                });
            }
        });
}
