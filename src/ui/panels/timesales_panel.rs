#![allow(dead_code)]

use eframe::egui;
use egui_extras::{Column, TableBuilder};

use crate::theme::colors;
use crate::types::{Side, Trade};

/// Render the Time & Sales (tape) panel as a scrolling table.
///
/// Most recent trades appear at the top. Rows are colored by aggressor side
/// with size-based highlighting: large trades get brighter colors, whale trades
/// get the brightest. A running delta accumulator is shown in the header.
pub fn show_timesales_panel(ui: &mut egui::Ui, trades: &[Trade]) {
    if trades.is_empty() {
        ui.colored_label(colors::TEXT_SECONDARY, "No trades yet.");
        return;
    }

    // Compute average quantity for size-based highlighting thresholds.
    let avg_qty = trades.iter().map(|t| t.qty).sum::<f64>() / trades.len() as f64;
    let large_threshold = avg_qty * 3.0;
    let whale_threshold = avg_qty * 10.0;

    // Running delta: sum of (buy qty - sell qty) across all trades.
    let running_delta: f64 = trades
        .iter()
        .map(|t| match t.side {
            Side::Bid => t.qty,
            Side::Ask => -t.qty,
        })
        .sum();

    let row_height = 20.0;
    let available_height = ui.available_height();
    let max_rows = ((available_height / row_height) as usize).min(trades.len());

    // Delta header summary.
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("T&S")
                .monospace()
                .size(colors::FONT_HEADER)
                .color(colors::TEXT_PRIMARY)
                .strong(),
        );
        ui.separator();
        let delta_color = if running_delta > 0.0 {
            colors::BULLISH
        } else if running_delta < 0.0 {
            colors::BEARISH
        } else {
            colors::TEXT_SECONDARY
        };
        let delta_sign = if running_delta > 0.0 { "+" } else { "" };
        ui.label(
            egui::RichText::new(format!(
                "Delta: {}{:.2}",
                delta_sign, running_delta
            ))
            .monospace()
            .size(colors::FONT_BODY)
            .color(delta_color)
            .strong(),
        );
        ui.separator();
        ui.label(
            egui::RichText::new(format!("{} trades", trades.len()))
                .monospace()
                .size(colors::FONT_SMALL)
                .color(colors::TEXT_SECONDARY),
        );
    });

    ui.add_space(2.0);

    TableBuilder::new(ui)
        .striped(false) // We handle alternating rows manually.
        .resizable(false)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::exact(90.0)) // Time HH:MM:SS.mmm
        .column(Column::exact(90.0)) // Price
        .column(Column::exact(70.0)) // Size
        .column(Column::remainder().at_least(40.0)) // Side
        .header(row_height, |mut header| {
            header.col(|ui| {
                ui.label(
                    egui::RichText::new("Time")
                        .monospace()
                        .size(colors::FONT_SMALL)
                        .color(colors::TEXT_SECONDARY)
                        .strong(),
                );
            });
            header.col(|ui| {
                ui.label(
                    egui::RichText::new("Price")
                        .monospace()
                        .size(colors::FONT_SMALL)
                        .color(colors::TEXT_SECONDARY)
                        .strong(),
                );
            });
            header.col(|ui| {
                ui.label(
                    egui::RichText::new("Size")
                        .monospace()
                        .size(colors::FONT_SMALL)
                        .color(colors::TEXT_SECONDARY)
                        .strong(),
                );
            });
            header.col(|ui| {
                ui.label(
                    egui::RichText::new("Side")
                        .monospace()
                        .size(colors::FONT_SMALL)
                        .color(colors::TEXT_SECONDARY)
                        .strong(),
                );
            });
        })
        .body(|body| {
            body.rows(row_height, max_rows, |mut row| {
                let idx = trades.len() - 1 - row.index();
                let trade = &trades[idx];

                // Determine color based on side and size classification.
                let color = trade_color(trade, large_threshold, whale_threshold);

                // Alternating row background.
                let is_alt_row = row.index() % 2 == 1;
                if is_alt_row {
                    row.set_bg_color(colors::BG_ROW_ALT);
                }

                // Time column: HH:MM:SS.mmm
                row.col(|ui| {
                    ui.label(
                        egui::RichText::new(format_ts(trade.ts))
                            .monospace()
                            .size(colors::FONT_SMALL)
                            .color(color),
                    );
                });

                // Price column.
                row.col(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{:.2}", trade.price))
                            .monospace()
                            .size(colors::FONT_SMALL)
                            .color(color),
                    );
                });

                // Size column — bold for large/whale trades.
                row.col(|ui| {
                    let mut text = egui::RichText::new(format_qty(trade.qty))
                        .monospace()
                        .size(colors::FONT_SMALL)
                        .color(color);
                    if trade.qty >= large_threshold {
                        text = text.strong();
                    }
                    ui.label(text);
                });

                // Side column.
                row.col(|ui| {
                    let side_label = match trade.side {
                        Side::Bid => "BUY",
                        Side::Ask => "SELL",
                    };
                    let mut text = egui::RichText::new(side_label)
                        .monospace()
                        .size(colors::FONT_SMALL)
                        .color(color);
                    if trade.qty >= whale_threshold {
                        text = text.strong();
                    }
                    ui.label(text);
                });
            });
        });
}

/// Pick the display color for a trade based on its side and relative size.
///
/// - Normal trades: `BULLISH` / `BEARISH`
/// - Large trades (qty > avg * 3): slightly brighter (interpolated)
/// - Whale trades (qty > avg * 10): `BULLISH_BRIGHT` / `BEARISH_BRIGHT`
fn trade_color(trade: &Trade, large_threshold: f64, whale_threshold: f64) -> egui::Color32 {
    match trade.side {
        Side::Bid => {
            if trade.qty >= whale_threshold {
                colors::BULLISH_BRIGHT
            } else if trade.qty >= large_threshold {
                lerp_color(colors::BULLISH, colors::BULLISH_BRIGHT, 0.5)
            } else {
                colors::BULLISH
            }
        }
        Side::Ask => {
            if trade.qty >= whale_threshold {
                colors::BEARISH_BRIGHT
            } else if trade.qty >= large_threshold {
                lerp_color(colors::BEARISH, colors::BEARISH_BRIGHT, 0.5)
            } else {
                colors::BEARISH
            }
        }
    }
}

/// Linearly interpolate between two colors.
fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let inv = 1.0 - t;
    egui::Color32::from_rgb(
        (a.r() as f32 * inv + b.r() as f32 * t) as u8,
        (a.g() as f32 * inv + b.g() as f32 * t) as u8,
        (a.b() as f32 * inv + b.b() as f32 * t) as u8,
    )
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
