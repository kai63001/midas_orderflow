#![allow(dead_code)]

use eframe::egui;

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
    ui.spacing_mut().item_spacing.y = 6.0;

    // Mode toggle.
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("MODE")
                .monospace()
                .size(10.0)
                .color(colors::TEXT_SECONDARY),
        );
        let live_color = if !state.is_replay_mode {
            colors::ACCENT_PRIMARY
        } else {
            colors::TEXT_SECONDARY
        };
        let replay_color = if state.is_replay_mode {
            colors::ACCENT_PRIMARY
        } else {
            colors::TEXT_SECONDARY
        };
        if ui
            .colored_label(live_color, egui::RichText::new("LIVE").strong().monospace())
            .clicked()
        {
            state.is_replay_mode = false;
        }
        ui.label(egui::RichText::new("|").color(colors::BORDER));
        if ui
            .colored_label(
                replay_color,
                egui::RichText::new("REPLAY").strong().monospace(),
            )
            .clicked()
        {
            state.is_replay_mode = true;
        }
    });

    ui.separator();

    if state.is_replay_mode {
        show_replay_controls(ui, state);
    } else {
        show_recording_controls(ui, state);
    }
}

fn show_replay_controls(ui: &mut egui::Ui, state: &mut ReplayState) {
    // File path.
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("File:")
                .monospace()
                .size(10.0)
                .color(colors::TEXT_SECONDARY),
        );
        ui.text_edit_singleline(&mut state.file_path);
    });

    if !state.file_path.is_empty() {
        ui.horizontal(|ui| {
            if ui
                .button(egui::RichText::new("LOAD").monospace().size(10.0))
                .clicked()
            {
                // TODO: Actually load replay file via ReplayPlayer.
            }
        });

        if state.replay_event_count > 0 {
            ui.label(
                egui::RichText::new(format!("{} events", state.replay_event_count))
                    .monospace()
                    .size(9.0)
                    .color(colors::TEXT_SECONDARY),
            );
        }
    }

    ui.add_space(4.0);

    // Playback controls.
    ui.horizontal(|ui| {
        if ui
            .button(if state.is_playing { "||" } else { "|>" })
            .clicked()
        {
            state.is_playing = !state.is_playing;
        }
        if ui.button("STEP").clicked() {
            // Single step.
        }

        ui.separator();

        ui.label(
            egui::RichText::new("Speed:")
                .monospace()
                .size(9.0)
                .color(colors::TEXT_SECONDARY),
        );
        for &speed in &[1.0_f32, 2.0, 10.0, 100.0] {
            let label = format!("{}x", speed as u32);
            let color = if (state.speed - speed).abs() < 0.1 {
                colors::ACCENT_PRIMARY
            } else {
                colors::TEXT_SECONDARY
            };
            if ui
                .colored_label(color, egui::RichText::new(&label).monospace().size(10.0))
                .clicked()
            {
                state.speed = speed;
            }
        }
    });

    // Progress bar.
    ui.add(
        egui::ProgressBar::new(state.replay_progress)
            .text(format!("{:.0}%", state.replay_progress * 100.0)),
    );
}

fn show_recording_controls(ui: &mut egui::Ui, state: &mut ReplayState) {
    ui.label(
        egui::RichText::new("RECORDING")
            .monospace()
            .size(10.0)
            .color(colors::TEXT_SECONDARY),
    );

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("File:")
                .monospace()
                .size(10.0)
                .color(colors::TEXT_SECONDARY),
        );
        ui.text_edit_singleline(&mut state.record_file_name);
    });

    ui.horizontal(|ui| {
        let rec_label = if state.is_recording { "STOP" } else { "REC" };
        let rec_color = if state.is_recording {
            colors::BEARISH
        } else {
            colors::ACCENT_PRIMARY
        };

        if ui
            .button(egui::RichText::new(rec_label).monospace().color(rec_color))
            .clicked()
        {
            state.is_recording = !state.is_recording;
        }

        if state.is_recording {
            ui.label(
                egui::RichText::new(format!("{} events", state.events_recorded))
                    .monospace()
                    .size(10.0)
                    .color(colors::ACCENT_PRIMARY),
            );
        }
    });
}
