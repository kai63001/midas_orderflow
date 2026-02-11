#![allow(dead_code)]

use eframe::egui;

use crate::engine::snapshot::BookTop;
use crate::theme::colors;

/// Render the Depth of Market (DOM) ladder panel.
pub fn show_dom_panel(
    ui: &mut egui::Ui,
    bids: &[(f64, f64)],
    asks: &[(f64, f64)],
    book_top: &BookTop,
) {
    ui.spacing_mut().item_spacing.y = 0.0;

    // Header.
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("DEPTH OF MARKET")
                .monospace()
                .size(10.0)
                .color(colors::ACCENT_PRIMARY),
        );
        if let Some(spread) = book_top.spread {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("Spread: {:.2}", spread))
                        .monospace()
                        .size(9.0)
                        .color(colors::TEXT_SECONDARY),
                );
            });
        }
    });

    ui.separator();

    if bids.is_empty() && asks.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new("Waiting for book data...")
                    .color(colors::TEXT_SECONDARY)
                    .italics(),
            );
        });
        return;
    }

    // Find max qty for normalization.
    let max_qty = bids
        .iter()
        .chain(asks.iter())
        .map(|(_, q)| *q)
        .fold(0.0_f64, f64::max)
        .max(0.001);

    let available_height = ui.available_height();
    let row_height = 16.0_f32;
    let visible_levels = ((available_height / row_height) as usize / 2).max(5);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Asks (top, reversed so lowest ask is at bottom of ask section).
            let visible_asks: Vec<_> = asks.iter().take(visible_levels).collect();
            for &(price, qty) in visible_asks.iter().rev() {
                render_dom_row(ui, *price, *qty, max_qty, false, row_height);
            }

            // Spread line.
            ui.separator();
            if let Some(mid) = book_top.mid_price {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("  MID {:.2}", mid))
                            .monospace()
                            .size(10.0)
                            .strong()
                            .color(colors::ACCENT_PRIMARY),
                    );
                });
            }
            ui.separator();

            // Bids (bottom).
            for (price, qty) in bids.iter().take(visible_levels) {
                render_dom_row(ui, *price, *qty, max_qty, true, row_height);
            }
        });
}

fn render_dom_row(
    ui: &mut egui::Ui,
    price: f64,
    qty: f64,
    max_qty: f64,
    is_bid: bool,
    row_height: f32,
) {
    let (rect, _response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), row_height),
        egui::Sense::hover(),
    );

    let painter = ui.painter();

    // Background bar (proportional to qty).
    let bar_ratio = (qty / max_qty).min(1.0) as f32;
    let bar_color = if is_bid {
        egui::Color32::from_rgba_unmultiplied(30, 160, 80, 40)
    } else {
        egui::Color32::from_rgba_unmultiplied(200, 50, 50, 40)
    };

    if is_bid {
        // Bid bar grows from left.
        let bar_width = rect.width() * 0.4 * bar_ratio;
        painter.rect_filled(
            egui::Rect::from_min_size(rect.left_top(), egui::vec2(bar_width, row_height)),
            0.0,
            bar_color,
        );
    } else {
        // Ask bar grows from right.
        let bar_width = rect.width() * 0.4 * bar_ratio;
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(rect.right() - bar_width, rect.top()),
                egui::vec2(bar_width, row_height),
            ),
            0.0,
            bar_color,
        );
    }

    // Qty text.
    let qty_text = if qty >= 1.0 {
        format!("{:.3}", qty)
    } else {
        format!("{:.4}", qty)
    };

    let text_color = if is_bid {
        colors::BULLISH
    } else {
        colors::BEARISH
    };
    let font = egui::FontId::monospace(10.0);

    if is_bid {
        // Qty on left, price on right.
        painter.text(
            egui::pos2(rect.left() + 4.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &qty_text,
            font.clone(),
            text_color,
        );
        painter.text(
            egui::pos2(rect.right() - 4.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            format!("{:.2}", price),
            font,
            colors::TEXT_PRIMARY,
        );
    } else {
        // Price on left, qty on right.
        painter.text(
            egui::pos2(rect.left() + 4.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            format!("{:.2}", price),
            font.clone(),
            colors::TEXT_PRIMARY,
        );
        painter.text(
            egui::pos2(rect.right() - 4.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            &qty_text,
            font,
            text_color,
        );
    }
}
