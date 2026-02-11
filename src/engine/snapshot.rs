#![allow(dead_code)]

use std::collections::HashMap;

use crate::config::Timeframe;
use crate::engine::liquidity_map::LiquidityLevel;
use crate::engine::volume_profile::ProfileLevels;
use crate::signals::regime::Regime;
use crate::signals::signal_types::Signal;
use crate::types::{Bar, Trade};

use super::footprint::FootprintBar;

/// Top-of-book summary for the UI thread.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BookTop {
    /// Best bid price and quantity.
    pub best_bid: Option<(f64, f64)>,
    /// Best ask price and quantity.
    pub best_ask: Option<(f64, f64)>,
    /// Spread (best ask - best bid).
    pub spread: Option<f64>,
    /// Mid price ((best bid + best ask) / 2).
    pub mid_price: Option<f64>,
}

/// Data quality status for the UI indicator.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum DataQualityStatus {
    /// No issues detected.
    #[default]
    Good,
    /// Minor issues (e.g., reconnected, short gap).
    Degraded(String),
    /// Significant data loss.
    Bad(String),
}

impl std::fmt::Display for DataQualityStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DataQualityStatus::Good => write!(f, "GOOD"),
            DataQualityStatus::Degraded(msg) => write!(f, "DEGRADED: {}", msg),
            DataQualityStatus::Bad(msg) => write!(f, "BAD: {}", msg),
        }
    }
}

/// Completed and in-progress bars for a single timeframe.
#[derive(Debug, Clone, Default)]
pub struct TimeframeBars {
    /// Completed bars for this timeframe.
    pub completed: Vec<Bar>,
    /// Current in-progress bar (not yet completed).
    pub building: Option<Bar>,
}

/// Flattened heatmap tile for efficient snapshot transfer.
#[derive(Debug, Clone, Copy)]
pub struct HeatmapSnapshotTile {
    pub time_bucket: i64,
    pub tick_index: i64,
    pub cumulative_qty: f64,
    pub update_count: u32,
    pub persistence_count: u32,
    pub swept: bool,
}

/// Immutable snapshot of all computed state, sent to the UI thread.
///
/// The compute thread builds a new `ComputeSnapshot` after processing each event
/// and publishes it via `ArcSwap` for lock-free reads from the render thread.
#[derive(Debug, Clone)]
pub struct ComputeSnapshot {
    /// Bars for all timeframes, keyed by `Timeframe`.
    pub bars: HashMap<Timeframe, TimeframeBars>,
    /// Top-of-book summary.
    pub book_top: BookTop,
    /// Completed footprint bars.
    pub footprint_bars: Vec<FootprintBar>,
    /// Current in-progress footprint bar (not yet completed).
    pub building_footprint: Option<FootprintBar>,
    /// CVD history: (timestamp_ms, cumulative_delta).
    pub cvd_history: Vec<(i64, f64)>,
    /// Current CVD value.
    pub cvd_current: f64,
    /// Current session VWAP value.
    pub vwap: f64,
    /// Recent trades (oldest first, for the time&sales panel).
    pub recent_trades: Vec<Trade>,
    /// Current data quality status.
    pub data_quality: DataQualityStatus,
    /// Timestamp (ms) of the last event that updated this snapshot.
    pub last_update_ts: i64,

    // ── New fields for full feature support ──
    /// Flattened heatmap tiles for rendering.
    pub heatmap_tiles: Vec<HeatmapSnapshotTile>,
    /// Max quantity across all heatmap tiles (for color normalization).
    pub heatmap_max_qty: f64,
    /// Tick size used for heatmap tile mapping.
    pub heatmap_tick_size: f64,
    /// Heatmap time bucket duration in ms.
    pub heatmap_bucket_ms: i64,
    /// Order book depth — top bid levels (price, qty), sorted descending by price.
    pub book_depth_bids: Vec<(f64, f64)>,
    /// Order book depth — top ask levels (price, qty), sorted ascending by price.
    pub book_depth_asks: Vec<(f64, f64)>,
    /// Active (non-expired) signals from signal manager.
    pub signals: Vec<Signal>,
    /// Current market regime detected from 1H bars.
    pub regime: Regime,
    /// Volume profile key levels (POC, VAH, VAL, HVN, LVN).
    pub volume_profile: Option<ProfileLevels>,
    /// Top liquidity levels sorted by strength.
    pub liquidity_levels: Vec<LiquidityLevel>,
}

impl ComputeSnapshot {
    /// Get completed bars for a given timeframe.
    pub fn bars_for(&self, tf: &Timeframe) -> &[Bar] {
        self.bars
            .get(tf)
            .map(|tb| tb.completed.as_slice())
            .unwrap_or(&[])
    }

    /// Get the building (in-progress) bar for a given timeframe.
    pub fn building_bar_for(&self, tf: &Timeframe) -> Option<&Bar> {
        self.bars.get(tf).and_then(|tb| tb.building.as_ref())
    }

    /// Convenience: completed 1H bars (context timeframe for signals).
    pub fn bars_1h(&self) -> &[Bar] {
        self.bars_for(&Timeframe::H1)
    }
}

impl Default for ComputeSnapshot {
    fn default() -> Self {
        Self {
            bars: HashMap::new(),
            book_top: BookTop::default(),
            footprint_bars: Vec::new(),
            building_footprint: None,
            cvd_history: Vec::new(),
            cvd_current: 0.0,
            vwap: 0.0,
            recent_trades: Vec::new(),
            data_quality: DataQualityStatus::Good,
            last_update_ts: 0,
            heatmap_tiles: Vec::new(),
            heatmap_max_qty: 0.0,
            heatmap_tick_size: 0.10,
            heatmap_bucket_ms: 1000,
            book_depth_bids: Vec::new(),
            book_depth_asks: Vec::new(),
            signals: Vec::new(),
            regime: Regime::Balanced,
            volume_profile: None,
            liquidity_levels: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_snapshot_is_empty() {
        let snap = ComputeSnapshot::default();
        assert!(snap.bars_for(&Timeframe::M5).is_empty());
        assert!(snap.bars_1h().is_empty());
        assert!(snap.building_bar_for(&Timeframe::M5).is_none());
        assert!(snap.book_top.best_bid.is_none());
        assert!(snap.footprint_bars.is_empty());
        assert!(snap.building_footprint.is_none());
        assert!(snap.cvd_history.is_empty());
        assert!((snap.cvd_current).abs() < f64::EPSILON);
        assert!((snap.vwap).abs() < f64::EPSILON);
        assert!(snap.recent_trades.is_empty());
        assert_eq!(snap.data_quality, DataQualityStatus::Good);
        assert_eq!(snap.last_update_ts, 0);
    }

    #[test]
    fn book_top_default() {
        let bt = BookTop::default();
        assert!(bt.best_bid.is_none());
        assert!(bt.best_ask.is_none());
        assert!(bt.spread.is_none());
        assert!(bt.mid_price.is_none());
    }

    #[test]
    fn data_quality_display() {
        assert_eq!(format!("{}", DataQualityStatus::Good), "GOOD");
        assert_eq!(
            format!("{}", DataQualityStatus::Degraded("reconnect".into())),
            "DEGRADED: reconnect"
        );
        assert_eq!(
            format!("{}", DataQualityStatus::Bad("gap detected".into())),
            "BAD: gap detected"
        );
    }

    #[test]
    fn bars_for_missing_timeframe() {
        let snap = ComputeSnapshot::default();
        assert!(snap.bars_for(&Timeframe::M15).is_empty());
        assert!(snap.building_bar_for(&Timeframe::M15).is_none());
    }
}
