#![allow(dead_code)]

use eframe::egui;
use egui_extras::{Column, TableBuilder};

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

/// Color for a strength value (0-100): low=dim text, mid=orange, high=green.
fn strength_color(strength: f64) -> egui::Color32 {
    if strength > 70.0 {
        colors::BULLISH
    } else if strength > 40.0 {
        colors::ACCENT_PRIMARY
    } else {
        colors::TEXT_SECONDARY
    }
}

/// Render the absorption lab panel.
pub fn show_absorption_panel(ui: &mut egui::Ui, footprint_bars: &[FootprintBar]) {
    ui.spacing_mut().item_spacing.y = 4.0;

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("ABSORPTION LAB")
                .monospace()
                .size(colors::FONT_HEADER)
                .color(colors::ACCENT_PRIMARY)
                .strong(),
        );
    });

    ui.separator();

    let clusters = detect_absorption(footprint_bars, 5.0);

    if clusters.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("No absorption patterns detected")
                    .monospace()
                    .size(colors::FONT_BODY)
                    .color(colors::TEXT_SECONDARY),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Absorption requires high volume with balanced delta across multiple bars")
                    .size(colors::FONT_TINY)
                    .color(colors::TEXT_DISABLED)
                    .italics(),
            );
        });
        return;
    }

    let available_height = ui.available_height();
    let row_height = 22.0;

    TableBuilder::new(ui)
        .striped(true)
        .resizable(false)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::exact(70.0))  // Price
        .column(Column::exact(65.0))  // Volume
        .column(Column::exact(55.0))  // Delta
        .column(Column::exact(35.0))  // Bars
        .column(Column::remainder())  // Strength (bar + number)
        .min_scrolled_height(0.0)
        .max_scroll_height(available_height)
        .header(18.0, |mut header| {
            header.col(|ui| {
                ui.label(
                    egui::RichText::new("Price")
                        .monospace()
                        .size(colors::FONT_TINY)
                        .color(colors::TEXT_SECONDARY),
                );
            });
            header.col(|ui| {
                ui.label(
                    egui::RichText::new("Volume")
                        .monospace()
                        .size(colors::FONT_TINY)
                        .color(colors::TEXT_SECONDARY),
                );
            });
            header.col(|ui| {
                ui.label(
                    egui::RichText::new("Delta")
                        .monospace()
                        .size(colors::FONT_TINY)
                        .color(colors::TEXT_SECONDARY),
                );
            });
            header.col(|ui| {
                ui.label(
                    egui::RichText::new("Bars")
                        .monospace()
                        .size(colors::FONT_TINY)
                        .color(colors::TEXT_SECONDARY),
                );
            });
            header.col(|ui| {
                ui.label(
                    egui::RichText::new("Strength")
                        .monospace()
                        .size(colors::FONT_TINY)
                        .color(colors::TEXT_SECONDARY),
                );
            });
        })
        .body(|body| {
            body.rows(row_height, clusters.len(), |mut row| {
                let idx = row.index();
                let cluster = &clusters[idx];

                // Price column
                row.col(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{:.2}", cluster.price))
                            .monospace()
                            .size(colors::FONT_SMALL)
                            .color(colors::TEXT_PRIMARY),
                    );
                });

                // Volume column
                row.col(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{:.1}", cluster.total_volume))
                            .monospace()
                            .size(colors::FONT_SMALL)
                            .color(colors::TEXT_PRIMARY),
                    );
                });

                // Delta column (color-coded)
                row.col(|ui| {
                    let delta_color = if cluster.delta > 0.0 {
                        colors::BULLISH
                    } else if cluster.delta < 0.0 {
                        colors::BEARISH
                    } else {
                        colors::TEXT_SECONDARY
                    };
                    let prefix = if cluster.delta > 0.0 { "+" } else { "" };
                    ui.label(
                        egui::RichText::new(format!("{}{:.1}", prefix, cluster.delta))
                            .monospace()
                            .size(colors::FONT_SMALL)
                            .color(delta_color),
                    );
                });

                // Bars column
                row.col(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{}", cluster.bar_count))
                            .monospace()
                            .size(colors::FONT_SMALL)
                            .color(colors::TEXT_PRIMARY),
                    );
                });

                // Strength column: gradient bar + numeric value
                row.col(|ui| {
                    ui.horizontal(|ui| {
                        let s_color = strength_color(cluster.strength);
                        let bar_max_width = 60.0_f32;
                        let bar_height = 10.0_f32;
                        let fill_frac = (cluster.strength as f32 / 100.0).clamp(0.0, 1.0);

                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(bar_max_width, bar_height),
                            egui::Sense::hover(),
                        );
                        let painter = ui.painter();

                        // Bar background
                        painter.rect_filled(
                            rect,
                            (bar_height / 2.0),
                            colors::BG_BASE,
                        );

                        // Filled portion
                        if fill_frac > 0.0 {
                            let fill_rect = egui::Rect::from_min_size(
                                rect.min,
                                egui::vec2(rect.width() * fill_frac, rect.height()),
                            );
                            painter.rect_filled(
                                fill_rect,
                                (bar_height / 2.0),
                                s_color,
                            );
                        }

                        // Numeric label
                        ui.label(
                            egui::RichText::new(format!("{:.0}", cluster.strength))
                                .monospace()
                                .size(colors::FONT_SMALL)
                                .strong()
                                .color(s_color),
                        );
                    });
                });
            });
        });
}
