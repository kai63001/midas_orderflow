#![allow(dead_code)]

use eframe::egui::{self, CornerRadius, Stroke};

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

/// Paint a small filled circle (dot indicator) at the given position.
fn paint_dot(ui: &mut egui::Ui, color: egui::Color32, radius: f32) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(radius * 2.0 + 2.0, radius * 2.0),
        egui::Sense::hover(),
    );
    let center = rect.center();
    ui.painter().circle_filled(center, radius, color);
}

/// Render a badge pill: colored dot + label text on a dark background.
fn badge_pill(
    ui: &mut egui::Ui,
    dot_color: egui::Color32,
    label: &str,
    text_color: egui::Color32,
    bg_color: egui::Color32,
) {
    let text = egui::RichText::new(label)
        .monospace()
        .size(colors::FONT_SMALL)
        .color(text_color)
        .strong();

    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::monospace(colors::FONT_SMALL),
        text_color,
    );
    let text_width = galley.size().x;
    let dot_radius = 3.5;
    let h_pad = 8.0;
    let dot_gap = 5.0;
    let pill_width = h_pad + dot_radius * 2.0 + dot_gap + text_width + h_pad;
    let pill_height = 20.0;

    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(pill_width, pill_height), egui::Sense::hover());

    let painter = ui.painter();

    // Pill background.
    painter.rect_filled(rect, CornerRadius::same(10), bg_color);

    // Dot.
    let dot_center = egui::pos2(rect.left() + h_pad + dot_radius, rect.center().y);
    painter.circle_filled(dot_center, dot_radius, dot_color);

    // Text.
    let text_pos = egui::pos2(
        dot_center.x + dot_radius + dot_gap,
        rect.center().y - galley.size().y * 0.5,
    );
    painter.galley(text_pos, galley, text_color);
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
        ui.spacing_mut().item_spacing.x = 16.0;

        // ── MIDAS title ──
        ui.label(
            egui::RichText::new("MIDAS")
                .strong()
                .size(colors::FONT_TITLE)
                .color(colors::ACCENT_PRIMARY),
        );

        ui.add_space(4.0);

        // ── Symbol ──
        ui.label(
            egui::RichText::new(&info.symbol)
                .monospace()
                .size(colors::FONT_HEADER)
                .color(colors::TEXT_PRIMARY)
                .strong(),
        );

        // ── Bar type ──
        ui.label(
            egui::RichText::new(&info.bar_type_label)
                .monospace()
                .size(colors::FONT_BODY)
                .color(colors::TEXT_SECONDARY),
        );

        // ── Timeframe selector ──
        let tf_label = format!("{}", state.active_timeframe);
        egui::ComboBox::from_id_salt("tf_selector")
            .selected_text(
                egui::RichText::new(&tf_label)
                    .monospace()
                    .size(colors::FONT_BODY),
            )
            .width(50.0)
            .show_ui(ui, |ui| {
                for tf in Timeframe::ALL_DISPLAY {
                    let label = format!("{tf}");
                    ui.selectable_value(
                        &mut state.active_timeframe,
                        tf,
                        egui::RichText::new(label)
                            .monospace()
                            .size(colors::FONT_BODY),
                    );
                }
            });

        // ── Spread (prominent) ──
        if let Some(spread) = info.spread {
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(format!("SPREAD {spread:.2}"))
                    .monospace()
                    .size(colors::FONT_BODY)
                    .color(colors::ACCENT_PRIMARY)
                    .strong(),
            );
        }

        // ── Right-aligned section ──
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;

            // ── FPS + Latency grouped ──
            let fps_color = if info.fps >= 55.0 {
                colors::TEXT_SECONDARY
            } else if info.fps >= 30.0 {
                colors::WARNING
            } else {
                colors::DANGER
            };
            ui.label(
                egui::RichText::new(format!("{:.0} FPS | {}ms", info.fps, info.latency_ms))
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(fps_color),
            );

            ui.add_space(4.0);

            // ── Quality badge pill ──
            {
                let (dot_color, q_label) = match info.quality {
                    QualityLevel::Good => (colors::QUALITY_GOOD, "GOOD"),
                    QualityLevel::Degraded => (colors::QUALITY_DEGRADED, "DEGRADED"),
                    QualityLevel::Bad => (colors::QUALITY_BAD, "BAD"),
                };
                badge_pill(
                    ui,
                    dot_color,
                    q_label,
                    colors::TEXT_PRIMARY,
                    colors::BG_ELEVATED,
                );
            }

            ui.add_space(4.0);

            // ── LIVE / REPLAY badge pill ──
            {
                let (dot_color, badge_text) = if info.is_live {
                    (colors::BADGE_LIVE, "LIVE")
                } else {
                    (colors::BADGE_REPLAY, "REPLAY")
                };
                badge_pill(
                    ui,
                    dot_color,
                    badge_text,
                    colors::TEXT_PRIMARY,
                    colors::BG_ELEVATED,
                );
            }

            ui.add_space(8.0);

            // ── Layout preset pill buttons (right-to-left, so reverse order) ──
            for preset in [
                LayoutPreset::DeepDive,
                LayoutPreset::Trading,
                LayoutPreset::Simple,
            ] {
                let is_active = state.active_layout == preset;
                let label_text = egui::RichText::new(preset.label())
                    .size(colors::FONT_SMALL)
                    .strong();

                let btn = if is_active {
                    egui::Button::new(label_text.color(colors::BG_BASE))
                        .fill(colors::ACCENT_PRIMARY)
                        .corner_radius(CornerRadius::same(12))
                        .stroke(Stroke::new(1.0, colors::ACCENT_PRIMARY))
                } else {
                    egui::Button::new(label_text.color(colors::TEXT_SECONDARY))
                        .fill(colors::BG_ELEVATED)
                        .corner_radius(CornerRadius::same(12))
                        .stroke(Stroke::new(1.0, colors::BORDER))
                };

                if ui.add(btn).clicked() && !is_active {
                    new_layout = Some(preset);
                }
            }
        });
    });

    new_layout
}
