#![allow(dead_code)]

use eframe::egui;

use crate::theme::colors;

/// Render a placeholder panel with a "Coming Soon" message.
///
/// Used for panels that are defined in the layout system but not yet
/// implemented (e.g. Heatmap, Absorption Lab, Replay, Settings).
pub fn show_placeholder(ui: &mut egui::Ui, name: &str) {
    ui.centered_and_justified(|ui| {
        ui.colored_label(
            colors::TEXT_SECONDARY,
            egui::RichText::new(format!("{name} -- Coming Soon")).monospace(),
        );
    });
}
