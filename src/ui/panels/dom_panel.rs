#![allow(dead_code)]

use eframe::egui::{self, CornerRadius, Stroke};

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

    // ── Compute total sizes for header summary ──
    let total_bid_size: f64 = bids.iter().map(|(_, q)| *q).sum();
    let total_ask_size: f64 = asks.iter().map(|(_, q)| *q).sum();

    // ── Header ──
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("DEPTH OF MARKET")
                .monospace()
                .size(colors::FONT_HEADER)
                .color(colors::ACCENT_PRIMARY)
                .strong(),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Ask total.
            ui.label(
                egui::RichText::new(format!("ASK {:.2}", total_ask_size))
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(colors::BEARISH),
            );
            ui.add_space(8.0);
            // Bid total.
            ui.label(
                egui::RichText::new(format!("BID {:.2}", total_bid_size))
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(colors::BULLISH),
            );
        });
    });

    ui.add_space(2.0);

    // ── Column header ──
    {
        let row_height = 16.0_f32;
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), row_height),
            egui::Sense::hover(),
        );
        let painter = ui.painter();
        let font = egui::FontId::monospace(colors::FONT_TINY);

        painter.text(
            egui::pos2(rect.left() + 4.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "CUM",
            font.clone(),
            colors::TEXT_DISABLED,
        );
        painter.text(
            egui::pos2(rect.left() + rect.width() * 0.22, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "QTY",
            font.clone(),
            colors::TEXT_DISABLED,
        );
        painter.text(
            egui::pos2(rect.center().x, rect.center().y),
            egui::Align2::CENTER_CENTER,
            "PRICE",
            font.clone(),
            colors::TEXT_DISABLED,
        );
        painter.text(
            egui::pos2(rect.right() - rect.width() * 0.22, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "QTY",
            font.clone(),
            colors::TEXT_DISABLED,
        );
        painter.text(
            egui::pos2(rect.right() - 4.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "CUM",
            font,
            colors::TEXT_DISABLED,
        );
    }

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

    // ── Find max qty for bar normalization ──
    let max_qty = bids
        .iter()
        .chain(asks.iter())
        .map(|(_, q)| *q)
        .fold(0.0_f64, f64::max)
        .max(0.001);

    let available_height = ui.available_height();
    let row_height = 20.0_f32;
    let visible_levels = ((available_height / row_height) as usize / 2).max(5);

    // ── Precompute cumulative depths ──
    let visible_asks: Vec<_> = asks.iter().take(visible_levels).collect();
    let visible_bids: Vec<_> = bids.iter().take(visible_levels).collect();

    // Ask cumulative: from best ask outward (index 0 = best ask = smallest cumulative).
    let mut ask_cumulative = Vec::with_capacity(visible_asks.len());
    {
        let mut cum = 0.0_f64;
        for &(_, qty) in &visible_asks {
            cum += qty;
            ask_cumulative.push(cum);
        }
    }

    // Bid cumulative: from best bid outward (index 0 = best bid = smallest cumulative).
    let mut bid_cumulative = Vec::with_capacity(visible_bids.len());
    {
        let mut cum = 0.0_f64;
        for &(_, qty) in &visible_bids {
            cum += qty;
            bid_cumulative.push(cum);
        }
    }

    // Max cumulative for normalization of cumulative bars (optional use).
    let _max_cum = ask_cumulative
        .last()
        .copied()
        .unwrap_or(0.0)
        .max(bid_cumulative.last().copied().unwrap_or(0.0))
        .max(0.001);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // ── Asks (top section, reversed so lowest ask is at bottom near spread) ──
            for (display_idx, (original_idx, &&(price, qty))) in visible_asks
                .iter()
                .enumerate()
                .collect::<Vec<_>>()
                .iter()
                .rev()
                .enumerate()
            {
                let is_best = *original_idx == 0;
                let cum = ask_cumulative[*original_idx];
                render_dom_row(
                    ui,
                    price,
                    qty,
                    cum,
                    max_qty,
                    false,
                    is_best,
                    display_idx,
                    row_height,
                );
            }

            // ── Spread line (centered, larger font) ──
            {
                let spread_height = 26.0_f32;
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), spread_height),
                    egui::Sense::hover(),
                );
                let painter = ui.painter();

                // Background highlight for spread row.
                painter.rect_filled(rect, 0.0, colors::BG_ELEVATED);

                // Top and bottom border lines.
                painter.line_segment(
                    [rect.left_top(), rect.right_top()],
                    Stroke::new(1.0, colors::BORDER),
                );
                painter.line_segment(
                    [rect.left_bottom(), rect.right_bottom()],
                    Stroke::new(1.0, colors::BORDER),
                );

                if let Some(mid) = book_top.mid_price {
                    let spread_text = if let Some(spread) = book_top.spread {
                        format!("MID {:.2}  |  SPREAD {:.2}", mid, spread)
                    } else {
                        format!("MID {:.2}", mid)
                    };

                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        &spread_text,
                        egui::FontId::monospace(colors::FONT_BODY),
                        colors::ACCENT_PRIMARY,
                    );
                }
            }

            // ── Bids (bottom section) ──
            for (display_idx, (price, qty)) in visible_bids.iter().enumerate() {
                let is_best = display_idx == 0;
                let cum = bid_cumulative[display_idx];
                render_dom_row(
                    ui,
                    *price,
                    *qty,
                    cum,
                    max_qty,
                    true,
                    is_best,
                    display_idx,
                    row_height,
                );
            }
        });
}

fn render_dom_row(
    ui: &mut egui::Ui,
    price: f64,
    qty: f64,
    cumulative: f64,
    max_qty: f64,
    is_bid: bool,
    is_best: bool,
    row_index: usize,
    row_height: f32,
) {
    let (rect, _response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), row_height),
        egui::Sense::hover(),
    );

    let painter = ui.painter();

    // ── Alternating row background ──
    let bg_color = if row_index % 2 == 1 {
        colors::BG_ROW_ALT
    } else {
        colors::BG_BASE
    };
    painter.rect_filled(rect, 0.0, bg_color);

    // ── Volume bar (proportional to qty) ──
    let bar_ratio = (qty / max_qty).min(1.0) as f32;
    let bar_max_width = rect.width() * 0.70;

    // Intensity gradient: blend dim color toward full color based on ratio.
    let bar_color = if is_bid {
        let base = colors::BULLISH_DIM;
        let bright = colors::BULLISH;
        lerp_color(base, bright, bar_ratio * 0.6)
    } else {
        let base = colors::BEARISH_DIM;
        let bright = colors::BEARISH;
        lerp_color(base, bright, bar_ratio * 0.6)
    };

    if is_bid {
        // Bid bar grows from left.
        let bar_width = bar_max_width * bar_ratio;
        painter.rect_filled(
            egui::Rect::from_min_size(rect.left_top(), egui::vec2(bar_width, row_height)),
            0.0,
            bar_color,
        );
    } else {
        // Ask bar grows from right.
        let bar_width = bar_max_width * bar_ratio;
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(rect.right() - bar_width, rect.top()),
                egui::vec2(bar_width, row_height),
            ),
            0.0,
            bar_color,
        );
    }

    // ── Best bid/ask accent border ──
    if is_best {
        let accent = if is_bid {
            colors::BULLISH
        } else {
            colors::BEARISH
        };
        painter.rect_stroke(
            rect.shrink(0.5),
            CornerRadius::same(0),
            Stroke::new(1.0, accent),
            egui::StrokeKind::Outside,
        );
    }

    // ── Text rendering ──
    let qty_text = if qty >= 1.0 {
        format!("{:.3}", qty)
    } else {
        format!("{:.4}", qty)
    };

    let cum_text = if cumulative >= 1.0 {
        format!("{:.2}", cumulative)
    } else {
        format!("{:.3}", cumulative)
    };

    let price_text = format!("{:.2}", price);

    let text_color = if is_bid {
        colors::BULLISH
    } else {
        colors::BEARISH
    };
    let price_color = if is_best {
        colors::TEXT_PRIMARY
    } else {
        colors::TEXT_SECONDARY
    };
    let cum_color = colors::TEXT_DISABLED;

    let font = egui::FontId::monospace(colors::FONT_SMALL);
    let font_cum = egui::FontId::monospace(colors::FONT_TINY);

    if is_bid {
        // Layout: CUM | QTY | PRICE (left to right).
        painter.text(
            egui::pos2(rect.left() + 4.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &cum_text,
            font_cum.clone(),
            cum_color,
        );
        painter.text(
            egui::pos2(rect.left() + rect.width() * 0.22, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &qty_text,
            font.clone(),
            text_color,
        );
        painter.text(
            egui::pos2(rect.center().x, rect.center().y),
            egui::Align2::CENTER_CENTER,
            &price_text,
            font,
            price_color,
        );
    } else {
        // Layout: PRICE | QTY | CUM (left to right, mirrored).
        painter.text(
            egui::pos2(rect.center().x, rect.center().y),
            egui::Align2::CENTER_CENTER,
            &price_text,
            font.clone(),
            price_color,
        );
        painter.text(
            egui::pos2(rect.right() - rect.width() * 0.22, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            &qty_text,
            font,
            text_color,
        );
        painter.text(
            egui::pos2(rect.right() - 4.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            &cum_text,
            font_cum,
            cum_color,
        );
    }
}

/// Linearly interpolate between two colors.
fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let r = (a.r() as f32 * (1.0 - t) + b.r() as f32 * t) as u8;
    let g = (a.g() as f32 * (1.0 - t) + b.g() as f32 * t) as u8;
    let b_val = (a.b() as f32 * (1.0 - t) + b.b() as f32 * t) as u8;
    let alpha = (a.a() as f32 * (1.0 - t) + b.a() as f32 * t) as u8;
    egui::Color32::from_rgba_unmultiplied(r, g, b_val, alpha)
}
