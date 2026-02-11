#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use crate::config::Timeframe;
use crate::planner::suggestions::TradePlan;
use crate::ui::panels::replay_panel::ReplayState;
use crate::ui::panels::settings_panel::PanelSettings;

/// Layout presets matching the three-tier UX defined in the spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutPreset {
    /// Beginner default: candles + signals + planner only.
    Simple,
    /// Intermediate: candles + footprint + signals + CVD.
    Trading,
    /// Advanced: full suite including DOM/heatmap, absorption, replay.
    DeepDive,
}

impl LayoutPreset {
    /// Cycle to the next layout preset.
    pub fn next(self) -> Self {
        match self {
            Self::Simple => Self::Trading,
            Self::Trading => Self::DeepDive,
            Self::DeepDive => Self::Simple,
        }
    }

    /// Human-readable label for the top bar.
    pub fn label(self) -> &'static str {
        match self {
            Self::Simple => "SIMPLE",
            Self::Trading => "TRADING",
            Self::DeepDive => "DEEP DIVE",
        }
    }
}

/// Mode for the trade planner panel's context linking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlannerMode {
    /// Planner is driven by the currently selected auto-signal.
    LinkedToSignal,
    /// Planner is driven by a manual crosshair pin on the chart.
    ManualFromCrosshair,
}

/// Shared UI state accessible by all panels and the top bar.
pub struct UIState {
    /// Active layout preset.
    pub active_layout: LayoutPreset,
    /// Active display timeframe selected by the user.
    pub active_timeframe: Timeframe,
    /// Whether the heatmap overlay is visible on the candle chart.
    pub show_heatmap_overlay: bool,
    /// Whether side docks (right panel) are visible.
    pub show_side_docks: bool,
    /// Currently selected auto-signal, if any.
    pub active_signal_id: Option<u64>,
    /// Pinned crosshair position: (timestamp_ms, price).
    pub pinned_crosshair: Option<(i64, f64)>,
    /// Current planner linking mode.
    pub planner_mode: PlannerMode,
    /// Generated trade plan for the active signal/crosshair.
    pub active_trade_plan: Option<TradePlan>,
    /// Whether the linked signal anchor is off-screen.
    pub signal_anchor_offscreen: bool,
    /// Replay panel state.
    pub replay_state: ReplayState,
    /// Panel-specific visual settings.
    pub panel_settings: PanelSettings,
}

impl Default for UIState {
    fn default() -> Self {
        Self {
            active_layout: LayoutPreset::Simple,
            active_timeframe: Timeframe::M5,
            show_heatmap_overlay: false,
            show_side_docks: true,
            active_signal_id: None,
            pinned_crosshair: None,
            planner_mode: PlannerMode::ManualFromCrosshair,
            active_trade_plan: None,
            signal_anchor_offscreen: false,
            replay_state: ReplayState::default(),
            panel_settings: PanelSettings::default(),
        }
    }
}
