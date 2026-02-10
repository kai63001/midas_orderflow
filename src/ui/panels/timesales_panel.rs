#![allow(dead_code)]

use eframe::egui;
use egui_extras::{Column, TableBuilder};

use crate::theme::colors;
use crate::types::{Side, Trade};

/// Render the Time & Sales (tape) panel as a scrolling table.
///
/// Most recent trades appear at the top. Rows are colored by aggressor side.
pub fn show_timesales_panel(ui: &mut egui::Ui, trades: &[Trade]) {
    if trades.is_empty() {
        ui.colored_label(colors::TEXT_SECONDARY, "No trades yet.");
        return;
    }

    let row_height = 18.0;
    let available_height = ui.available_height();
    let max_rows = ((available_height / row_height) as usize).min(trades.len());

    TableBuilder::new(ui)
        .striped(true)
        .resizable(false)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::exact(75.0)) // Time
        .column(Column::exact(90.0)) // Price
        .column(Column::exact(65.0)) // Size
        .column(Column::exact(40.0)) // Side
        .header(row_height, |mut header| {
            header.col(|ui| {
                ui.colored_label(
                    colors::TEXT_SECONDARY,
                    egui::RichText::new("Time").monospace().small(),
                );
            });
            header.col(|ui| {
                ui.colored_label(
                    colors::TEXT_SECONDARY,
                    egui::RichText::new("Price").monospace().small(),
                );
            });
            header.col(|ui| {
                ui.colored_label(
                    colors::TEXT_SECONDARY,
                    egui::RichText::new("Size").monospace().small(),
                );
            });
            header.col(|ui| {
                ui.colored_label(
                    colors::TEXT_SECONDARY,
                    egui::RichText::new("Side").monospace().small(),
                );
            });
        })
        .body(|body| {
            // Show most recent trades first (reversed).
            body.rows(row_height, max_rows, |mut row| {
                let idx = trades.len() - 1 - row.index();
                let trade = &trades[idx];
                let color = match trade.side {
                    Side::Bid => colors::BULLISH,
                    Side::Ask => colors::BEARISH,
                };

                row.col(|ui| {
                    ui.colored_label(
                        color,
                        egui::RichText::new(format_ts(trade.ts)).monospace().small(),
                    );
                });
                row.col(|ui| {
                    ui.colored_label(
                        color,
                        egui::RichText::new(format!("{:.2}", trade.price))
                            .monospace()
                            .small(),
                    );
                });
                row.col(|ui| {
                    ui.colored_label(
                        color,
                        egui::RichText::new(format_qty(trade.qty))
                            .monospace()
                            .small(),
                    );
                });
                row.col(|ui| {
                    let side_label = match trade.side {
                        Side::Bid => "BUY",
                        Side::Ask => "SELL",
                    };
                    ui.colored_label(color, egui::RichText::new(side_label).monospace().small());
                });
            });
        });
}

/// Format a timestamp (ms epoch) into HH:MM:SS.mmm.
fn format_ts(ts_ms: i64) -> String {
    let total_secs = (ts_ms / 1000) % 86400;
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    let ms = ts_ms % 1000;
    format!("{h:02}:{m:02}:{s:02}.{ms:03}")
}

/// Format a quantity for compact display.
fn format_qty(qty: f64) -> String {
    if qty >= 1000.0 {
        format!("{:.1}k", qty / 1000.0)
    } else if qty >= 1.0 {
        format!("{:.2}", qty)
    } else {
        format!("{:.4}", qty)
    }
}
