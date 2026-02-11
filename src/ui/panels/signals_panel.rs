#![allow(dead_code)]

use eframe::egui;

use crate::signals::regime::Regime;
use crate::signals::signal_types::Signal;
use crate::theme::colors;

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Render the signals panel with regime header, signal list with score bars,
/// colored score badges, age timers, and expandable "why" reasons.
///
/// * `signals`         — currently active signals, newest first.
/// * `regime`          — the detected higher-TF regime.
/// * `active_signal_id`— mutable; the currently selected signal (if any).
/// * `current_ts`      — current timestamp in ms-since-epoch for age calculation.
pub fn show_signals_panel(
    ui: &mut egui::Ui,
    signals: &[Signal],
    regime: Regime,
    active_signal_id: &mut Option<u64>,
    current_ts: i64,
) {
    ui.spacing_mut().item_spacing.y = 4.0;

    // ---- Regime header (large pill badge) ----
    render_regime_header(ui, regime);

    ui.add_space(4.0);
    ui.separator();
    ui.add_space(2.0);

    // ---- Signal count summary ----
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!(
                "{} active signal{}",
                signals.len(),
                if signals.len() == 1 { "" } else { "s" }
            ))
            .monospace()
            .size(colors::FONT_SMALL)
            .color(colors::TEXT_SECONDARY),
        );
    });

    if signals.is_empty() {
        ui.add_space(16.0);
        ui.centered_and_justified(|ui| {
            ui.label(
                egui::RichText::new("No active signals")
                    .color(colors::TEXT_SECONDARY)
                    .italics()
                    .size(colors::FONT_BODY),
            );
        });
        return;
    }

    ui.add_space(2.0);

    // ---- Signal list (scrollable) ----
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for signal in signals.iter().rev() {
                let is_active = *active_signal_id == Some(signal.id);

                let frame_stroke_color = if is_active {
                    colors::ACCENT_PRIMARY
                } else {
                    colors::BORDER
                };
                let frame_fill = if is_active {
                    colors::BG_HIGHLIGHT
                } else {
                    colors::BG_PANEL
                };

                let response = egui::Frame::NONE
                    .stroke(egui::Stroke::new(
                        if is_active { 2.0 } else { 1.0 },
                        frame_stroke_color,
                    ))
                    .inner_margin(egui::Margin::same(8))
                    .outer_margin(egui::Margin::symmetric(0, 2))
                    .corner_radius(6.0)
                    .fill(frame_fill)
                    .show(ui, |ui| {
                        render_signal_card(ui, signal, is_active, current_ts);
                    });

                // Click to toggle selection.
                if response.response.interact(egui::Sense::click()).clicked() {
                    if is_active {
                        *active_signal_id = None;
                    } else {
                        *active_signal_id = Some(signal.id);
                    }
                }
            }
        });
}

// ---------------------------------------------------------------------------
// Regime header
// ---------------------------------------------------------------------------

fn regime_label(regime: Regime) -> &'static str {
    match regime {
        Regime::TrendUp => "TREND UP",
        Regime::TrendDown => "TREND DOWN",
        Regime::Balanced => "BALANCED",
        Regime::HighVolChaos => "HIGH VOL CHAOS",
    }
}

fn regime_color(regime: Regime) -> egui::Color32 {
    match regime {
        Regime::TrendUp => colors::BULLISH,
        Regime::TrendDown => colors::BEARISH,
        Regime::Balanced => colors::ACCENT_PRIMARY,
        Regime::HighVolChaos => colors::WARNING,
    }
}

/// Render a large pill-style badge for the current regime.
fn render_regime_header(ui: &mut egui::Ui, regime: Regime) {
    let color = regime_color(regime);
    let label = regime_label(regime);

    ui.horizontal(|ui| {
        // Large pill badge for regime.
        let pill_padding = egui::vec2(12.0, 4.0);

        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::monospace(colors::FONT_HEADER),
            colors::BG_BASE,
        );
        let desired_size = galley.size() + pill_padding * 2.0;
        let (rect, _response) = ui.allocate_exact_size(desired_size, egui::Sense::hover());

        // Draw pill background.
        ui.painter()
            .rect_filled(rect, rect.height() / 2.0, color);

        // Draw text centered.
        let text_pos = rect.center() - galley.size() / 2.0;
        ui.painter().galley(text_pos, galley, color);

        // Playbook hint next to the badge.
        let playbook = match regime {
            Regime::TrendUp | Regime::TrendDown => "Trend Ride",
            Regime::Balanced => "Mean Reversion",
            Regime::HighVolChaos => "Caution",
        };
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(playbook)
                .monospace()
                .size(colors::FONT_BODY)
                .color(colors::TEXT_SECONDARY)
                .italics(),
        );
    });
}

// ---------------------------------------------------------------------------
// Individual signal card
// ---------------------------------------------------------------------------

fn render_signal_card(ui: &mut egui::Ui, signal: &Signal, is_active: bool, current_ts: i64) {
    let score = signal.total_score();
    let name = signal.signal_type.to_string();

    // ---- Row 1: Name + Score badge + Age ----
    ui.horizontal(|ui| {
        // Signal name.
        ui.label(
            egui::RichText::new(&name)
                .monospace()
                .size(colors::FONT_BODY)
                .color(colors::TEXT_PRIMARY)
                .strong(),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Age timer.
            let age_text = format_age(current_ts, signal.created_ts);
            ui.label(
                egui::RichText::new(&age_text)
                    .monospace()
                    .size(colors::FONT_TINY)
                    .color(colors::TEXT_SECONDARY),
            );

            ui.add_space(6.0);

            // Score badge (colored pill).
            render_score_badge(ui, score);

            ui.add_space(6.0);

            // Anchor price.
            ui.label(
                egui::RichText::new(format!("@ {:.2}", signal.anchor_price))
                    .monospace()
                    .size(colors::FONT_TINY)
                    .color(colors::TEXT_SECONDARY),
            );
        });
    });

    ui.add_space(2.0);

    // ---- Row 2: Score bar (6px height, gradient from red to green) ----
    render_score_bar(ui, score);

    // ---- Row 3: "Why" reasons ----
    // Expanded by default for the active signal, collapsed for others.
    if !signal.why.is_empty() {
        if is_active {
            ui.add_space(4.0);
            for reason in &signal.why {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("  -")
                            .monospace()
                            .size(colors::FONT_TINY)
                            .color(colors::ACCENT_PRIMARY_DIM),
                    );
                    ui.label(
                        egui::RichText::new(reason)
                            .monospace()
                            .size(colors::FONT_TINY)
                            .color(colors::TEXT_SECONDARY),
                    );
                });
            }
        } else {
            // Collapsed: show a small hint.
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(format!(
                    "  {} reason{} (click to expand)",
                    signal.why.len(),
                    if signal.why.len() == 1 { "" } else { "s" },
                ))
                .monospace()
                .size(colors::FONT_TINY)
                .color(colors::TEXT_SECONDARY)
                .italics(),
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Score badge (colored pill with number)
// ---------------------------------------------------------------------------

fn render_score_badge(ui: &mut egui::Ui, score: u8) {
    let (badge_color, text_color) = score_badge_colors(score);

    let label_text = format!("{}", score);
    let pill_padding = egui::vec2(6.0, 2.0);

    let galley = ui.painter().layout_no_wrap(
        label_text.clone(),
        egui::FontId::monospace(colors::FONT_SMALL),
        text_color,
    );
    let desired_size = galley.size() + pill_padding * 2.0;
    let (rect, _) = ui.allocate_exact_size(desired_size, egui::Sense::hover());

    // Pill background.
    ui.painter()
        .rect_filled(rect, rect.height() / 2.0, badge_color);

    // Text centered.
    let text_pos = rect.center() - galley.size() / 2.0;
    ui.painter().galley(text_pos, galley, badge_color);
}

/// Determine badge background and text colors based on score thresholds.
///   - score < 50  -> red (DANGER)
///   - 50..=75     -> orange (WARNING)
///   - > 75        -> green (BULLISH)
fn score_badge_colors(score: u8) -> (egui::Color32, egui::Color32) {
    if score > 75 {
        (colors::BULLISH, colors::BG_BASE)
    } else if score >= 50 {
        (colors::ACCENT_PRIMARY, colors::BG_BASE)
    } else {
        (colors::DANGER, colors::TEXT_PRIMARY)
    }
}

// ---------------------------------------------------------------------------
// Score bar (6px gradient bar)
// ---------------------------------------------------------------------------

fn render_score_bar(ui: &mut egui::Ui, score: u8) {
    let bar_height = 6.0;
    let total_width = ui.available_width();
    let filled_width = total_width * (score as f32 / 100.0);

    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(total_width, bar_height), egui::Sense::hover());
    let painter = ui.painter();

    // Background track.
    painter.rect_filled(rect, 3.0, colors::BG_ELEVATED);

    // Filled portion with gradient color based on score.
    if filled_width > 0.0 {
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(filled_width, bar_height));
        let fill_color = score_gradient_color(score);
        painter.rect_filled(fill_rect, 3.0, fill_color);
    }
}

/// Compute a gradient color from red (score=0) through orange (score=50) to green (score=100).
fn score_gradient_color(score: u8) -> egui::Color32 {
    let t = score as f32 / 100.0;
    if t < 0.5 {
        // Red -> Orange (0.0 -> 0.5)
        let local_t = t / 0.5;
        lerp_color(colors::DANGER, colors::WARNING, local_t)
    } else {
        // Orange -> Green (0.5 -> 1.0)
        let local_t = (t - 0.5) / 0.5;
        lerp_color(colors::WARNING, colors::BULLISH, local_t)
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Linearly interpolate between two colors.
fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let inv = 1.0 - t;
    egui::Color32::from_rgb(
        (a.r() as f32 * inv + b.r() as f32 * t) as u8,
        (a.g() as f32 * inv + b.g() as f32 * t) as u8,
        (a.b() as f32 * inv + b.b() as f32 * t) as u8,
    )
}

/// Format the age of a signal relative to `now_ts`.
/// Both timestamps are in milliseconds since epoch.
///
/// Output examples: "2s", "45s", "3m 12s", "1h 5m".
fn format_age(now_ts: i64, created_ts: i64) -> String {
    let diff_ms = (now_ts - created_ts).max(0);
    let total_secs = diff_ms / 1000;

    if total_secs < 60 {
        format!("{}s ago", total_secs)
    } else if total_secs < 3600 {
        let m = total_secs / 60;
        let s = total_secs % 60;
        if s == 0 {
            format!("{}m ago", m)
        } else {
            format!("{}m {}s ago", m, s)
        }
    } else {
        let h = total_secs / 3600;
        let m = (total_secs % 3600) / 60;
        if m == 0 {
            format!("{}h ago", h)
        } else {
            format!("{}h {}m ago", h, m)
        }
    }
}
