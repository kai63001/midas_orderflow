#![allow(dead_code)]

use egui_dock::DockState;
use serde::{Deserialize, Serialize};

use super::state::LayoutPreset;

/// Unique panel identifier used as the tab value in `egui_dock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PanelId {
    Candles,
    Footprint,
    Cvd,
    TimeSales,
    Heatmap,
    Dom,
    Signals,
    Planner,
    Absorption,
    Replay,
    Settings,
}

impl PanelId {
    /// Human-readable title shown on dock tabs.
    pub fn title(self) -> &'static str {
        match self {
            Self::Candles => "Candles",
            Self::Footprint => "Footprint",
            Self::Cvd => "CVD",
            Self::TimeSales => "Time & Sales",
            Self::Heatmap => "Heatmap",
            Self::Dom => "DOM",
            Self::Signals => "Signals",
            Self::Planner => "Trade Planner",
            Self::Absorption => "Absorption Lab",
            Self::Replay => "Replay",
            Self::Settings => "Settings",
        }
    }
}

impl std::fmt::Display for PanelId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.title())
    }
}

/// Build a `DockState` for the given layout preset.
pub fn create_layout(preset: LayoutPreset) -> DockState<PanelId> {
    match preset {
        LayoutPreset::Simple => create_simple_layout(),
        LayoutPreset::Trading => create_trading_layout(),
        LayoutPreset::DeepDive => create_deep_dive_layout(),
    }
}

/// SIMPLE layout: candles main area, signals tab at the bottom.
fn create_simple_layout() -> DockState<PanelId> {
    let mut dock = DockState::new(vec![PanelId::Candles]);
    let surface = dock.main_surface_mut();

    // Split the main node vertically: candles on top (70%), signals on bottom (30%).
    let [_top, _bottom] = surface.split_below(
        egui_dock::NodeIndex::root(),
        0.70,
        vec![PanelId::Signals, PanelId::Planner],
    );

    dock
}

/// TRADING layout: candles top, footprint below, signals + CVD on right side.
fn create_trading_layout() -> DockState<PanelId> {
    let mut dock = DockState::new(vec![PanelId::Candles]);
    let surface = dock.main_surface_mut();

    // Split vertically: candles top (65%), footprint bottom (35%).
    let [top, _bottom] =
        surface.split_below(egui_dock::NodeIndex::root(), 0.65, vec![PanelId::Footprint]);

    // Split the top area horizontally: candles left (75%), signals+CVD right (25%).
    let [_left, _right] = surface.split_right(top, 0.75, vec![PanelId::Signals, PanelId::Cvd]);

    dock
}

/// DEEP DIVE layout: candles + footprint main, heatmap right, bottom tabs.
fn create_deep_dive_layout() -> DockState<PanelId> {
    let mut dock = DockState::new(vec![PanelId::Candles]);
    let surface = dock.main_surface_mut();

    // Split vertically: main area top (60%), bottom tabs (40%).
    let [top, _bottom] = surface.split_below(
        egui_dock::NodeIndex::root(),
        0.60,
        vec![
            PanelId::Signals,
            PanelId::Cvd,
            PanelId::TimeSales,
            PanelId::Absorption,
        ],
    );

    // Split top area: candles+footprint left (70%), heatmap+DOM right (30%).
    let [left, _right] = surface.split_right(top, 0.70, vec![PanelId::Heatmap, PanelId::Dom]);

    // Split the left portion vertically: candles top, footprint bottom.
    let [_candles, _footprint] = surface.split_below(left, 0.60, vec![PanelId::Footprint]);

    dock
}
