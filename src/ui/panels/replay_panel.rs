#![allow(dead_code)]

use eframe::egui::{self, CornerRadius, RichText, Stroke};

use crate::theme::colors;

/// Replay panel state.
#[derive(Debug, Default)]
pub struct ReplayState {
    pub is_replay_mode: bool,
    pub file_path: String,
    pub is_playing: bool,
    pub is_recording: bool,
    pub speed: f32,
    pub record_file_name: String,
    pub events_recorded: u64,
    pub replay_progress: f32,
    pub replay_event_count: u64,
}

/// Render the replay panel.
pub fn show_replay_panel(ui: &mut egui::Ui, state: &mut ReplayState) {
    ui.spacing_mut().item_spacing.y = colors::ITEM_GAP;

    // ── Mode Toggle (Segmented Control) ──────────────────────────────
    ui.add_space(colors::ITEM_GAP);
    show_mode_toggle(ui, state);

    ui.add_space(colors::SECTION_GAP);

    // ── Thin separator line ──────────────────────────────────────────
    let sep_rect = ui.available_rect_before_wrap();
    let y = ui.cursor().top();
    ui.painter().hline(
        sep_rect.x_range(),
        y,
        Stroke::new(1.0, colors::BORDER_LIGHT),
    );
    ui.add_space(colors::SECTION_GAP);

    // ── Content based on mode ────────────────────────────────────────
    if state.is_replay_mode {
        show_replay_controls(ui, state);
    } else {
        show_recording_controls(ui, state);
    }
}

// ─── Mode Toggle ─────────────────────────────────────────────────────

fn show_mode_toggle(ui: &mut egui::Ui, state: &mut ReplayState) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("MODE")
                .monospace()
                .size(colors::FONT_SMALL)
                .color(colors::TEXT_SECONDARY),
        );

        ui.add_space(8.0);

        // Segmented pill container
        let pill_height = 24.0;
        let pill_width = 65.0;
        let total_width = pill_width * 2.0;

        let (rect, _response) =
            ui.allocate_exact_size(egui::vec2(total_width, pill_height), egui::Sense::hover());

        // Outer pill background
        ui.painter().rect_filled(
            rect,
            (pill_height / 2.0),
            colors::BG_BASE,
        );
        ui.painter().rect_stroke(
            rect,
            (pill_height / 2.0),
            Stroke::new(1.0, colors::BORDER),
            egui::StrokeKind::Outside,
        );

        // Left half: LIVE
        let live_rect = egui::Rect::from_min_size(rect.min, egui::vec2(pill_width, pill_height));
        let live_resp = ui.interact(live_rect, ui.id().with("mode_live"), egui::Sense::click());
        if live_resp.clicked() {
            state.is_replay_mode = false;
        }

        // Right half: REPLAY
        let replay_rect = egui::Rect::from_min_size(
            egui::pos2(rect.min.x + pill_width, rect.min.y),
            egui::vec2(pill_width, pill_height),
        );
        let replay_resp =
            ui.interact(replay_rect, ui.id().with("mode_replay"), egui::Sense::click());
        if replay_resp.clicked() {
            state.is_replay_mode = true;
        }

        // Active segment highlight
        let active_rect = if state.is_replay_mode {
            replay_rect
        } else {
            live_rect
        };
        ui.painter().rect_filled(
            active_rect.shrink(1.5),
            (pill_height / 2.0 - 1.5),
            colors::ACCENT_PRIMARY_DIM,
        );

        // Labels
        let live_color = if !state.is_replay_mode {
            colors::TEXT_PRIMARY
        } else {
            colors::TEXT_SECONDARY
        };
        let replay_color = if state.is_replay_mode {
            colors::TEXT_PRIMARY
        } else {
            colors::TEXT_SECONDARY
        };

        ui.painter().text(
            live_rect.center(),
            egui::Align2::CENTER_CENTER,
            "LIVE",
            egui::FontId::monospace(colors::FONT_SMALL),
            live_color,
        );
        ui.painter().text(
            replay_rect.center(),
            egui::Align2::CENTER_CENTER,
            "REPLAY",
            egui::FontId::monospace(colors::FONT_SMALL),
            replay_color,
        );
    });
}

// ─── Replay Controls ─────────────────────────────────────────────────

fn show_replay_controls(ui: &mut egui::Ui, state: &mut ReplayState) {
    // Section header
    ui.label(
        RichText::new("REPLAY FILE")
            .monospace()
            .size(colors::FONT_SMALL)
            .color(colors::TEXT_SECONDARY),
    );
    ui.add_space(colors::ITEM_GAP);

    // File path input with styled frame
    egui::Frame::NONE
        .fill(colors::BG_BASE)
        .inner_margin(egui::Margin::same(6.0))
        .corner_radius(CornerRadius::same(6))
        .stroke(Stroke::new(1.0, colors::BORDER))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("\u{1F4C2}")
                        .size(colors::FONT_BODY),
                );
                let te = egui::TextEdit::singleline(&mut state.file_path)
                    .hint_text(
                        RichText::new("path/to/recording.midas")
                            .monospace()
                            .color(colors::TEXT_DISABLED),
                    )
                    .font(egui::FontId::monospace(colors::FONT_BODY))
                    .text_color(colors::TEXT_PRIMARY)
                    .desired_width(ui.available_width() - 8.0)
                    .frame(false);
                ui.add(te);
            });
        });

    ui.add_space(colors::ITEM_GAP);

    // Load button + event count
    if !state.file_path.is_empty() {
        ui.horizontal(|ui| {
            let load_btn = egui::Button::new(
                RichText::new("LOAD")
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(colors::TEXT_PRIMARY),
            )
            .fill(colors::BG_ELEVATED)
            .stroke(Stroke::new(1.0, colors::ACCENT_PRIMARY))
            .corner_radius(CornerRadius::same(4));

            if ui.add(load_btn).clicked() {
                // TODO: Actually load replay file via ReplayPlayer.
            }

            if state.replay_event_count > 0 {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("{} events loaded", state.replay_event_count))
                        .monospace()
                        .size(colors::FONT_SMALL)
                        .color(colors::ACCENT_SECONDARY),
                );
            }
        });
    }

    ui.add_space(colors::SECTION_GAP);

    // ── Playback Controls ────────────────────────────────────────────
    ui.label(
        RichText::new("PLAYBACK")
            .monospace()
            .size(colors::FONT_SMALL)
            .color(colors::TEXT_SECONDARY),
    );
    ui.add_space(colors::ITEM_GAP);

    ui.horizontal(|ui| {
        // Play / Pause button
        let (play_icon, play_tooltip) = if state.is_playing {
            ("\u{23F8}", "Pause")
        } else {
            ("\u{25B6}", "Play")
        };

        let play_fill = if state.is_playing {
            colors::ACCENT_PRIMARY_DIM
        } else {
            colors::BG_ELEVATED
        };
        let play_stroke = if state.is_playing {
            colors::ACCENT_PRIMARY
        } else {
            colors::BORDER_FOCUS
        };

        let play_btn = egui::Button::new(
            RichText::new(play_icon)
                .size(14.0)
                .color(colors::TEXT_PRIMARY),
        )
        .fill(play_fill)
        .stroke(Stroke::new(1.0, play_stroke))
        .corner_radius(CornerRadius::same(4))
        .min_size(egui::vec2(32.0, 24.0));

        if ui.add(play_btn).on_hover_text(play_tooltip).clicked() {
            state.is_playing = !state.is_playing;
        }

        // Step forward button
        let step_btn = egui::Button::new(
            RichText::new("\u{23ED}")
                .size(14.0)
                .color(colors::TEXT_PRIMARY),
        )
        .fill(colors::BG_ELEVATED)
        .stroke(Stroke::new(1.0, colors::BORDER_FOCUS))
        .corner_radius(CornerRadius::same(4))
        .min_size(egui::vec2(32.0, 24.0));

        if ui.add(step_btn).on_hover_text("Step forward").clicked() {
            // TODO: Single step forward.
        }
    });

    ui.add_space(colors::SECTION_GAP);

    // ── Speed Selector (Pill Group) ──────────────────────────────────
    ui.label(
        RichText::new("SPEED")
            .monospace()
            .size(colors::FONT_SMALL)
            .color(colors::TEXT_SECONDARY),
    );
    ui.add_space(colors::ITEM_GAP);

    show_speed_selector(ui, state);

    ui.add_space(colors::SECTION_GAP);

    // ── Progress Bar ─────────────────────────────────────────────────
    ui.label(
        RichText::new("PROGRESS")
            .monospace()
            .size(colors::FONT_SMALL)
            .color(colors::TEXT_SECONDARY),
    );
    ui.add_space(colors::ITEM_GAP);

    show_progress_bar(ui, state);
}

fn show_speed_selector(ui: &mut egui::Ui, state: &mut ReplayState) {
    let speeds: &[(f32, &str)] = &[(1.0, "1x"), (2.0, "2x"), (10.0, "10x"), (100.0, "100x")];

    ui.horizontal(|ui| {
        let pill_height = 22.0;
        let pill_widths: &[f32] = &[36.0, 36.0, 40.0, 48.0];
        let total_width: f32 = pill_widths.iter().sum();

        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(total_width, pill_height), egui::Sense::hover());

        // Outer pill background
        ui.painter().rect_filled(
            rect,
            (pill_height / 2.0),
            colors::BG_BASE,
        );
        ui.painter().rect_stroke(
            rect,
            (pill_height / 2.0),
            Stroke::new(1.0, colors::BORDER),
            egui::StrokeKind::Outside,
        );

        let mut x_offset = 0.0_f32;
        for (i, &(speed, label)) in speeds.iter().enumerate() {
            let w = pill_widths[i];
            let seg_rect = egui::Rect::from_min_size(
                egui::pos2(rect.min.x + x_offset, rect.min.y),
                egui::vec2(w, pill_height),
            );

            let is_active = (state.speed - speed).abs() < 0.1;

            let resp = ui.interact(
                seg_rect,
                ui.id().with(format!("speed_{}", i)),
                egui::Sense::click(),
            );
            if resp.clicked() {
                state.speed = speed;
            }

            // Active highlight
            if is_active {
                ui.painter().rect_filled(
                    seg_rect.shrink(1.5),
                    (pill_height / 2.0 - 1.5),
                    colors::ACCENT_PRIMARY_DIM,
                );
            }

            let text_color = if is_active {
                colors::TEXT_PRIMARY
            } else {
                colors::TEXT_SECONDARY
            };

            ui.painter().text(
                seg_rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::monospace(colors::FONT_SMALL),
                text_color,
            );

            x_offset += w;
        }
    });
}

fn show_progress_bar(ui: &mut egui::Ui, state: &ReplayState) {
    let bar_height = 16.0;
    let available_width = ui.available_width();
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(available_width, bar_height), egui::Sense::hover());

    // Track background
    ui.painter().rect_filled(
        rect,
        (bar_height / 2.0),
        colors::BG_BASE,
    );
    ui.painter().rect_stroke(
        rect,
        (bar_height / 2.0),
        Stroke::new(1.0, colors::BORDER_LIGHT),
        egui::StrokeKind::Outside,
    );

    // Filled portion
    let progress = state.replay_progress.clamp(0.0, 1.0);
    if progress > 0.001 {
        let fill_width = (rect.width() * progress).max(bar_height);
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(fill_width, bar_height));
        ui.painter().rect_filled(
            fill_rect,
            (bar_height / 2.0),
            colors::ACCENT_PRIMARY_DIM,
        );
    }

    // Percentage label
    let pct_text = format!("{:.0}%", progress * 100.0);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        pct_text,
        egui::FontId::monospace(colors::FONT_SMALL),
        colors::TEXT_PRIMARY,
    );
}

// ─── Recording Controls ──────────────────────────────────────────────

fn show_recording_controls(ui: &mut egui::Ui, state: &mut ReplayState) {
    // Section header
    ui.label(
        RichText::new("LIVE RECORDING")
            .monospace()
            .size(colors::FONT_SMALL)
            .color(colors::TEXT_SECONDARY),
    );
    ui.add_space(colors::ITEM_GAP);

    // File name input
    egui::Frame::NONE
        .fill(colors::BG_BASE)
        .inner_margin(egui::Margin::same(6.0))
        .corner_radius(CornerRadius::same(6))
        .stroke(Stroke::new(1.0, colors::BORDER))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("\u{1F4BE}")
                        .size(colors::FONT_BODY),
                );
                let te = egui::TextEdit::singleline(&mut state.record_file_name)
                    .hint_text(
                        RichText::new("recording_name.midas")
                            .monospace()
                            .color(colors::TEXT_DISABLED),
                    )
                    .font(egui::FontId::monospace(colors::FONT_BODY))
                    .text_color(colors::TEXT_PRIMARY)
                    .desired_width(ui.available_width() - 8.0)
                    .frame(false);
                ui.add(te);
            });
        });

    ui.add_space(colors::SECTION_GAP);

    // Record / Stop button + event counter
    ui.horizontal(|ui| {
        let (rec_label, rec_fill, rec_stroke_color, rec_text_color) = if state.is_recording {
            (
                "\u{23F9}  STOP",
                colors::BEARISH,
                colors::BEARISH,
                colors::TEXT_PRIMARY,
            )
        } else {
            (
                "\u{23FA}  REC",
                colors::BG_ELEVATED,
                colors::ACCENT_PRIMARY,
                colors::ACCENT_PRIMARY,
            )
        };

        let rec_btn = egui::Button::new(
            RichText::new(rec_label)
                .monospace()
                .size(colors::FONT_BODY)
                .color(rec_text_color),
        )
        .fill(rec_fill)
        .stroke(Stroke::new(1.0, rec_stroke_color))
        .corner_radius(CornerRadius::same(4))
        .min_size(egui::vec2(80.0, 26.0));

        if ui.add(rec_btn).clicked() {
            state.is_recording = !state.is_recording;
        }

        if state.is_recording {
            ui.add_space(8.0);

            // Pulsing dot indicator
            let dot_rect = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover()).0;
            ui.painter().circle_filled(
                dot_rect.center(),
                3.5,
                colors::BEARISH,
            );

            ui.label(
                RichText::new(format!("{} events", state.events_recorded))
                    .monospace()
                    .size(colors::FONT_SMALL)
                    .color(colors::ACCENT_PRIMARY),
            );
        }
    });
}
