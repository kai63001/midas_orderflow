#![allow(dead_code)]

use eframe::egui;

use crate::config::Timeframe;

use super::state::UIState;

/// Process global hotkeys. Returns `true` if the layout changed and the dock
/// state needs to be rebuilt by the caller.
pub fn handle_hotkeys(ctx: &egui::Context, state: &mut UIState) -> bool {
    let mut layout_changed = false;

    ctx.input(|input| {
        // F2: cycle layout preset (Simple -> Trading -> DeepDive -> Simple).
        if input.key_pressed(egui::Key::F2) {
            state.active_layout = state.active_layout.next();
            layout_changed = true;
        }

        // F3: toggle side docks visibility.
        if input.key_pressed(egui::Key::F3) {
            state.show_side_docks = !state.show_side_docks;
        }

        // F4: toggle heatmap overlay on the candle chart.
        if input.key_pressed(egui::Key::F4) {
            state.show_heatmap_overlay = !state.show_heatmap_overlay;
        }

        // F5: cycle display timeframe (1m -> 5m -> 15m -> 1H -> 1m).
        if input.key_pressed(egui::Key::F5) {
            let all = Timeframe::ALL_DISPLAY;
            let idx = all
                .iter()
                .position(|t| *t == state.active_timeframe)
                .unwrap_or(0);
            state.active_timeframe = all[(idx + 1) % all.len()];
        }
    });

    layout_changed
}
