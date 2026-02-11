#![allow(dead_code)]

use std::sync::Arc;

use arc_swap::ArcSwap;
use eframe::egui;
use egui_dock::{DockArea, DockState, Style, TabViewer};

use crate::config::AppConfig;
use crate::engine::snapshot::{ComputeSnapshot, DataQualityStatus};
use crate::engine::spawn_compute_thread;
use crate::ingest::{IngestHandle, spawn_ingest_thread};
use crate::theme::{self, colors};
use crate::ui::chart::ChartState;
use crate::ui::hotkeys::handle_hotkeys;
use crate::ui::layout::{PanelId, create_layout};
use crate::ui::panels::{
    absorption_panel::show_absorption_panel,
    candle_panel::{CandlePanelOverlays, show_candle_panel},
    cvd_panel::show_cvd_panel,
    dom_panel::show_dom_panel,
    footprint_panel::show_footprint_panel,
    heatmap_panel::show_heatmap_panel,
    planner_panel::show_planner_panel,
    replay_panel::show_replay_panel,
    settings_panel::show_settings_panel,
    signals_panel::show_signals_panel,
    timesales_panel::show_timesales_panel,
};
use crate::ui::state::{LayoutPreset, UIState};
use crate::ui::top_bar::{QualityLevel, TopBarInfo, show_top_bar};

/// Main application state implementing eframe::App.
pub struct MidasApp {
    config: AppConfig,
    theme_applied: bool,

    // Pipeline handles
    ingest_handle: Option<IngestHandle>,
    snapshot_handle: Arc<ArcSwap<ComputeSnapshot>>,

    // UI state
    ui_state: UIState,
    dock_state: DockState<PanelId>,

    // Independent chart states (each panel has its own pan/zoom).
    candle_chart_state: ChartState,
    footprint_chart_state: ChartState,
    heatmap_chart_state: ChartState,

    // Cached snapshot for the current frame (avoids repeated ArcSwap loads).
    frame_snapshot: Arc<ComputeSnapshot>,
}

impl MidasApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let config = AppConfig::default();

        // Spawn ingest → compute pipeline.
        let (ingest_handle, rx) = spawn_ingest_thread(&config);
        let snapshot_handle = spawn_compute_thread(&config, rx);

        let dock_state = create_layout(LayoutPreset::Simple);
        let frame_snapshot = snapshot_handle.load_full();

        Self {
            config,
            theme_applied: false,
            ingest_handle: Some(ingest_handle),
            snapshot_handle,
            ui_state: UIState::default(),
            dock_state,
            candle_chart_state: ChartState::default(),
            footprint_chart_state: ChartState::default(),
            heatmap_chart_state: ChartState::default(),
            frame_snapshot,
        }
    }
}

impl Drop for MidasApp {
    fn drop(&mut self) {
        if let Some(mut handle) = self.ingest_handle.take() {
            handle.shutdown();
        }
    }
}

impl eframe::App for MidasApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.theme_applied {
            theme::apply_theme(ctx);
            self.theme_applied = true;
        }

        // Request continuous repainting for live data.
        ctx.request_repaint();

        // Load latest compute snapshot for this frame.
        self.frame_snapshot = self.snapshot_handle.load_full();

        // Handle global hotkeys (F2/F3/F4/F5).
        let layout_changed = handle_hotkeys(ctx, &mut self.ui_state);
        if layout_changed {
            self.dock_state = create_layout(self.ui_state.active_layout);
        }

        // Build top bar info from snapshot.
        let snap = &self.frame_snapshot;
        let quality = match &snap.data_quality {
            DataQualityStatus::Good => QualityLevel::Good,
            DataQualityStatus::Degraded(_) => QualityLevel::Degraded,
            DataQualityStatus::Bad(_) => QualityLevel::Bad,
        };

        let latency_ms = if snap.last_update_ts > 0 {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            (now_ms - snap.last_update_ts).max(0)
        } else {
            0
        };

        let top_bar_info = TopBarInfo {
            symbol: self.config.instrument.symbol.clone(),
            bar_type_label: format!("{}", self.config.bar_type),
            fps: 1.0 / ctx.input(|i| i.predicted_dt),
            latency_ms,
            quality,
            is_live: !self.ui_state.replay_state.is_replay_mode,
            spread: snap.book_top.spread,
        };

        // ── Auto-follow + auto-fit for each chart state independently ──

        let active_tf = self.ui_state.active_timeframe;

        // Candle chart state.
        self.candle_chart_state.follow_live();
        if self.candle_chart_state.auto_scale_price {
            let active_bars = snap.bars_for(&active_tf);
            if !active_bars.is_empty() {
                self.candle_chart_state.auto_fit_price(active_bars);
            } else if !snap.recent_trades.is_empty() {
                self.candle_chart_state.auto_fit_trades(&snap.recent_trades);
            }
        }

        // Footprint chart state.
        self.footprint_chart_state.follow_live();
        if self.footprint_chart_state.auto_scale_price {
            let mut fp_bars: Vec<_> = snap.footprint_bars.clone();
            if let Some(building) = &snap.building_footprint {
                fp_bars.push(building.clone());
            }
            if !fp_bars.is_empty() {
                self.footprint_chart_state.auto_fit_footprint(&fp_bars);
            } else if !snap.recent_trades.is_empty() {
                self.footprint_chart_state
                    .auto_fit_trades(&snap.recent_trades);
            }
        }

        // Heatmap chart state.
        self.heatmap_chart_state.follow_live();
        if self.heatmap_chart_state.auto_scale_price {
            let active_bars = snap.bars_for(&active_tf);
            if !active_bars.is_empty() {
                self.heatmap_chart_state.auto_fit_price(active_bars);
            } else if !snap.recent_trades.is_empty() {
                self.heatmap_chart_state
                    .auto_fit_trades(&snap.recent_trades);
            }
        }

        // Render top bar.
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            if let Some(new_layout) = show_top_bar(ui, &mut self.ui_state, &top_bar_info) {
                self.ui_state.active_layout = new_layout;
                self.dock_state = create_layout(new_layout);
            }
        });

        // Render docking area.
        let snap = Arc::clone(&self.frame_snapshot);

        // Combine completed bars + the in-progress building bar for the active timeframe.
        let active_tf = self.ui_state.active_timeframe;
        let mut display_bars = snap.bars_for(&active_tf).to_vec();
        if let Some(building) = snap.building_bar_for(&active_tf) {
            display_bars.push(building.clone());
        }

        let last_price = snap.recent_trades.last().map(|t| t.price);

        // Save pre-render crosshair positions to detect which panel updated.
        let old_candle_cross = self.candle_chart_state.crosshair_pos;
        let old_fp_cross = self.footprint_chart_state.crosshair_pos;

        let candle_chart_state = &mut self.candle_chart_state;
        let footprint_chart_state = &mut self.footprint_chart_state;
        let heatmap_chart_state = &mut self.heatmap_chart_state;
        let ui_state = &mut self.ui_state;
        let config = &mut self.config;

        let mut tab_viewer = MidasTabViewer {
            snapshot: &snap,
            display_bars,
            candle_chart_state,
            footprint_chart_state,
            heatmap_chart_state,
            ui_state,
            config,
            last_price,
        };

        let mut dock_style = Style::from_egui(ctx.style().as_ref());
        dock_style.separator.width = 3.0;
        dock_style.separator.extra_interact_width = 6.0;
        dock_style.separator.color_idle = colors::BORDER;
        dock_style.separator.color_hovered = colors::ACCENT_PRIMARY;
        dock_style.separator.color_dragged = colors::ACCENT_PRIMARY;
        DockArea::new(&mut self.dock_state)
            .style(dock_style)
            .show(ctx, &mut tab_viewer);

        // ── Crosshair-only sync between panels ──
        if self.candle_chart_state.crosshair_pos != old_candle_cross {
            self.footprint_chart_state.crosshair_pos = self.candle_chart_state.crosshair_pos;
            self.heatmap_chart_state.crosshair_pos = self.candle_chart_state.crosshair_pos;
        } else if self.footprint_chart_state.crosshair_pos != old_fp_cross {
            self.candle_chart_state.crosshair_pos = self.footprint_chart_state.crosshair_pos;
            self.heatmap_chart_state.crosshair_pos = self.footprint_chart_state.crosshair_pos;
        }
    }
}

/// Tab viewer implementation for egui_dock.
struct MidasTabViewer<'a> {
    snapshot: &'a ComputeSnapshot,
    display_bars: Vec<crate::types::Bar>,
    candle_chart_state: &'a mut ChartState,
    footprint_chart_state: &'a mut ChartState,
    heatmap_chart_state: &'a mut ChartState,
    ui_state: &'a mut UIState,
    config: &'a mut AppConfig,
    last_price: Option<f64>,
}

impl TabViewer for MidasTabViewer<'_> {
    type Tab = PanelId;

    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        tab.title().into()
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        match tab {
            PanelId::Candles => {
                let overlays = CandlePanelOverlays {
                    show_heatmap_overlay: self.ui_state.show_heatmap_overlay,
                    heatmap_tiles: &self.snapshot.heatmap_tiles,
                    heatmap_max_qty: self.snapshot.heatmap_max_qty,
                    heatmap_tick_size: self.snapshot.heatmap_tick_size,
                    heatmap_bucket_ms: self.snapshot.heatmap_bucket_ms,
                    signals: &self.snapshot.signals,
                    active_signal_id: self.ui_state.active_signal_id,
                    trade_plan: self.ui_state.active_trade_plan.as_ref(),
                };
                show_candle_panel(
                    ui,
                    self.candle_chart_state,
                    &self.display_bars,
                    self.snapshot.vwap,
                    self.last_price,
                    &mut self.ui_state.active_timeframe,
                    Some(&overlays),
                );
            }
            PanelId::Footprint => {
                let fp = &self.ui_state.panel_settings.footprint;
                show_footprint_panel(
                    ui,
                    self.footprint_chart_state,
                    &self.snapshot.footprint_bars,
                    self.snapshot.building_footprint.as_ref(),
                    &mut self.ui_state.active_timeframe,
                    fp.imbalance_ratio,
                    fp.show_poc,
                    fp.show_value_area,
                );
            }
            PanelId::Cvd => {
                show_cvd_panel(
                    ui,
                    self.candle_chart_state,
                    &self.snapshot.cvd_history,
                    &mut self.ui_state.active_timeframe,
                );
            }
            PanelId::TimeSales => {
                show_timesales_panel(ui, &self.snapshot.recent_trades);
            }
            PanelId::Heatmap => {
                show_heatmap_panel(
                    ui,
                    self.heatmap_chart_state,
                    &self.snapshot.heatmap_tiles,
                    self.snapshot.heatmap_max_qty,
                    self.snapshot.heatmap_tick_size,
                    self.snapshot.heatmap_bucket_ms,
                    &mut self.ui_state.active_timeframe,
                    &mut self.ui_state.panel_settings.heatmap.opacity,
                    &mut self.ui_state.panel_settings.heatmap.color_scheme,
                );
            }
            PanelId::Dom => {
                show_dom_panel(
                    ui,
                    &self.snapshot.book_depth_bids,
                    &self.snapshot.book_depth_asks,
                    &self.snapshot.book_top,
                );
            }
            PanelId::Signals => {
                show_signals_panel(
                    ui,
                    &self.snapshot.signals,
                    self.snapshot.regime,
                    &mut self.ui_state.active_signal_id,
                    self.snapshot.last_update_ts,
                );
            }
            PanelId::Planner => {
                let plan = self.ui_state.active_trade_plan.clone();
                show_planner_panel(
                    ui,
                    plan.as_ref(),
                    self.ui_state,
                    &self.config.instrument.symbol,
                );
            }
            PanelId::Absorption => {
                show_absorption_panel(ui, &self.snapshot.footprint_bars);
            }
            PanelId::Replay => {
                show_replay_panel(ui, &mut self.ui_state.replay_state);
            }
            PanelId::Settings => {
                show_settings_panel(ui, self.config, &mut self.ui_state.panel_settings);
            }
        }
    }

    fn closeable(&mut self, _tab: &mut Self::Tab) -> bool {
        false
    }
}
