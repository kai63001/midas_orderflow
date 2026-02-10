#![allow(dead_code)]

use std::collections::BTreeMap;

use crate::types::{Bar, Side, Trade};

/// A single price level within a footprint bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FootprintLevel {
    /// Volume traded by passive bids (aggressive sellers hitting bids).
    pub bid_vol: f64,
    /// Volume traded by passive asks (aggressive buyers lifting asks).
    pub ask_vol: f64,
}

impl FootprintLevel {
    /// Create an empty footprint level.
    pub fn new() -> Self {
        Self {
            bid_vol: 0.0,
            ask_vol: 0.0,
        }
    }

    /// Delta at this level: ask_vol - bid_vol (positive = buying pressure).
    pub fn delta(&self) -> f64 {
        self.ask_vol - self.bid_vol
    }

    /// Total volume at this level.
    pub fn total(&self) -> f64 {
        self.bid_vol + self.ask_vol
    }

    /// Imbalance ratio: the larger side divided by the smaller side.
    /// Returns `f64::INFINITY` if one side is zero.
    /// Returns 1.0 if both sides are zero.
    pub fn imbalance_ratio(&self) -> f64 {
        if self.bid_vol == 0.0 && self.ask_vol == 0.0 {
            return 1.0;
        }
        let (bigger, smaller) = if self.ask_vol >= self.bid_vol {
            (self.ask_vol, self.bid_vol)
        } else {
            (self.bid_vol, self.ask_vol)
        };
        if smaller == 0.0 {
            return f64::INFINITY;
        }
        bigger / smaller
    }

    /// Which side dominates: true if ask_vol > bid_vol (buy imbalance).
    pub fn is_buy_imbalance(&self) -> bool {
        self.ask_vol > self.bid_vol
    }
}

impl Default for FootprintLevel {
    fn default() -> Self {
        Self::new()
    }
}

/// A complete footprint bar: per-level bid/ask volume within a single bar period.
#[derive(Debug, Clone, PartialEq)]
pub struct FootprintBar {
    /// Bar start timestamp (ms).
    pub start_ts: i64,
    /// Bar end timestamp (ms).
    pub end_ts: i64,
    /// Per-level data, keyed by tick_index (cluster tick).
    pub levels: BTreeMap<i64, FootprintLevel>,
    /// Cluster size in price units (e.g., 1.0 for $1 clusters on BTCUSDT with 0.1 tick).
    pub cluster_size: f64,
}

impl FootprintBar {
    /// Create a new empty footprint bar.
    pub fn new(start_ts: i64, cluster_size: f64) -> Self {
        Self {
            start_ts,
            end_ts: start_ts,
            levels: BTreeMap::new(),
            cluster_size,
        }
    }

    /// Map a trade price to its cluster tick index.
    #[inline]
    fn price_to_cluster_tick(&self, price: f64) -> i64 {
        if self.cluster_size <= 0.0 {
            return 0;
        }
        (price / self.cluster_size).floor() as i64
    }

    /// Convert a cluster tick index back to its base price.
    #[inline]
    fn cluster_tick_to_price(&self, tick: i64) -> f64 {
        tick as f64 * self.cluster_size
    }

    /// Record a trade in this footprint bar.
    ///
    /// `Side::Bid` (buyer aggressor / lifting ask) adds to `ask_vol`.
    /// `Side::Ask` (seller aggressor / hitting bid) adds to `bid_vol`.
    pub fn on_trade(&mut self, trade: &Trade) {
        let tick = self.price_to_cluster_tick(trade.price);
        let level = self.levels.entry(tick).or_default();

        match trade.side {
            Side::Bid => level.ask_vol += trade.qty,
            Side::Ask => level.bid_vol += trade.qty,
        }

        if trade.ts > self.end_ts {
            self.end_ts = trade.ts;
        }
    }

    /// Price of POC (Point of Control): the cluster level with the highest total volume.
    /// Returns the base price of that cluster.
    pub fn poc_price(&self) -> Option<f64> {
        self.levels
            .iter()
            .max_by(|a, b| {
                a.1.total()
                    .partial_cmp(&b.1.total())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(&tick, _)| self.cluster_tick_to_price(tick))
    }

    /// Total delta across all levels.
    pub fn total_delta(&self) -> f64 {
        self.levels.values().map(|l| l.delta()).sum()
    }

    /// Total volume across all levels.
    pub fn total_volume(&self) -> f64 {
        self.levels.values().map(|l| l.total()).sum()
    }

    /// Levels where the imbalance ratio exceeds the given threshold.
    ///
    /// Returns tick indices of imbalanced levels.
    pub fn imbalanced_levels(&self, ratio: f64) -> Vec<i64> {
        self.levels
            .iter()
            .filter(|(_, level)| level.imbalance_ratio() >= ratio)
            .map(|(&tick, _)| tick)
            .collect()
    }

    /// Find runs of consecutive imbalanced levels ("stacked imbalances").
    ///
    /// An imbalance is a level where the ratio exceeds `ratio` AND the imbalance
    /// direction is the same (all buy or all sell). Returns ranges as
    /// `(start_tick, end_tick)` inclusive, where the run length >= `min_consecutive`.
    pub fn stacked_imbalances(&self, ratio: f64, min_consecutive: usize) -> Vec<(i64, i64)> {
        if min_consecutive == 0 {
            return Vec::new();
        }

        let imbalanced: Vec<(i64, bool)> = self
            .levels
            .iter()
            .filter(|(_, level)| level.imbalance_ratio() >= ratio)
            .map(|(&tick, level)| (tick, level.is_buy_imbalance()))
            .collect();

        if imbalanced.is_empty() {
            return Vec::new();
        }

        let mut results = Vec::new();
        let mut run_start = imbalanced[0].0;
        let mut run_end = imbalanced[0].0;
        let mut run_dir = imbalanced[0].1;
        let mut run_len: usize = 1;

        for &(tick, is_buy) in &imbalanced[1..] {
            // Consecutive: tick is exactly 1 more than run_end, same direction.
            if tick == run_end + 1 && is_buy == run_dir {
                run_end = tick;
                run_len += 1;
            } else {
                // End the current run if long enough.
                if run_len >= min_consecutive {
                    results.push((run_start, run_end));
                }
                // Start a new run.
                run_start = tick;
                run_end = tick;
                run_dir = is_buy;
                run_len = 1;
            }
        }

        // Don't forget the last run.
        if run_len >= min_consecutive {
            results.push((run_start, run_end));
        }

        results
    }
}

/// Manages footprint bars in sync with the bar builder.
///
/// The `FootprintEngine` maintains the current in-progress footprint bar
/// and a history of completed footprint bars.
#[derive(Debug, Clone)]
pub struct FootprintEngine {
    /// Completed footprint bars (oldest first).
    pub history: Vec<FootprintBar>,
    /// Current in-progress footprint bar, if any.
    pub current: Option<FootprintBar>,
    /// Cluster size in price units.
    cluster_size: f64,
    /// Maximum number of historical bars to retain.
    max_history: usize,
}

impl FootprintEngine {
    /// Create a new `FootprintEngine`.
    ///
    /// * `cluster_size` — price units per cluster (e.g., 1.0 for $1 clusters).
    /// * `max_history` — maximum completed bars to keep.
    pub fn new(cluster_size: f64, max_history: usize) -> Self {
        Self {
            history: Vec::new(),
            current: None,
            cluster_size,
            max_history,
        }
    }

    /// Record a trade in the current footprint bar.
    ///
    /// If there is no current bar, one is started with the trade's timestamp.
    pub fn on_trade(&mut self, trade: &Trade) {
        let bar = self
            .current
            .get_or_insert_with(|| FootprintBar::new(trade.ts, self.cluster_size));
        bar.on_trade(trade);
    }

    /// Called when the bar builder emits a completed bar.
    ///
    /// Finalizes the current footprint bar and moves it to history.
    /// A new footprint bar is NOT started until the next trade arrives.
    pub fn on_bar_complete(&mut self, completed_bar: &Bar) {
        if let Some(mut fp_bar) = self.current.take() {
            fp_bar.start_ts = completed_bar.start_ts;
            fp_bar.end_ts = completed_bar.end_ts;
            self.history.push(fp_bar);

            // Evict oldest if over limit.
            if self.history.len() > self.max_history {
                let excess = self.history.len() - self.max_history;
                self.history.drain(..excess);
            }
        }
    }

    /// Access the current (incomplete) footprint bar.
    pub fn current_bar(&self) -> Option<&FootprintBar> {
        self.current.as_ref()
    }

    /// Access the history of completed footprint bars.
    pub fn completed_bars(&self) -> &[FootprintBar] {
        &self.history
    }

    /// Reset the engine, discarding all state.
    pub fn reset(&mut self) {
        self.history.clear();
        self.current = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Bar, BarType, Ohlc, Side, Trade};

    fn make_trade(ts: i64, price: f64, qty: f64, side: Side) -> Trade {
        Trade {
            ts,
            price,
            qty,
            side,
        }
    }

    // ── FootprintLevel tests ──

    #[test]
    fn level_new_is_zero() {
        let level = FootprintLevel::new();
        assert!((level.bid_vol).abs() < f64::EPSILON);
        assert!((level.ask_vol).abs() < f64::EPSILON);
        assert!((level.delta()).abs() < f64::EPSILON);
        assert!((level.total()).abs() < f64::EPSILON);
    }

    #[test]
    fn level_delta_and_total() {
        let level = FootprintLevel {
            bid_vol: 3.0,
            ask_vol: 7.0,
        };
        assert!((level.delta() - 4.0).abs() < f64::EPSILON);
        assert!((level.total() - 10.0).abs() < f64::EPSILON);
    }

    #[test]
    fn level_imbalance_ratio() {
        let level = FootprintLevel {
            bid_vol: 1.0,
            ask_vol: 4.0,
        };
        assert!((level.imbalance_ratio() - 4.0).abs() < f64::EPSILON);
        assert!(level.is_buy_imbalance());
    }

    #[test]
    fn level_imbalance_ratio_zero_side() {
        let level = FootprintLevel {
            bid_vol: 0.0,
            ask_vol: 5.0,
        };
        assert!(level.imbalance_ratio().is_infinite());
    }

    #[test]
    fn level_imbalance_ratio_both_zero() {
        let level = FootprintLevel::new();
        assert!((level.imbalance_ratio() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn level_sell_imbalance() {
        let level = FootprintLevel {
            bid_vol: 10.0,
            ask_vol: 2.0,
        };
        assert!(!level.is_buy_imbalance());
        assert!((level.imbalance_ratio() - 5.0).abs() < f64::EPSILON);
    }

    // ── FootprintBar tests ──

    #[test]
    fn footprint_bar_on_trade() {
        let mut fp = FootprintBar::new(1000, 1.0); // $1 clusters

        // Side::Ask (seller aggressor) -> bid_vol
        fp.on_trade(&make_trade(1000, 42_500.5, 2.0, Side::Ask));
        // Side::Bid (buyer aggressor) -> ask_vol
        fp.on_trade(&make_trade(1001, 42_500.8, 1.0, Side::Bid));
        // Side::Ask (seller aggressor) -> bid_vol
        fp.on_trade(&make_trade(1002, 42_501.2, 3.0, Side::Ask));

        // 42500.5 and 42500.8 should be in cluster 42500 (tick = 42500).
        // 42501.2 should be in cluster 42501 (tick = 42501).
        assert_eq!(fp.levels.len(), 2);

        let level_500 = fp.levels.get(&42500).expect("cluster 42500");
        // Trade 1 (Ask,2.0) -> bid_vol; Trade 2 (Bid,1.0) -> ask_vol
        assert!((level_500.bid_vol - 2.0).abs() < f64::EPSILON);
        assert!((level_500.ask_vol - 1.0).abs() < f64::EPSILON);

        let level_501 = fp.levels.get(&42501).expect("cluster 42501");
        // Trade 3 (Ask,3.0) -> bid_vol
        assert!((level_501.bid_vol - 3.0).abs() < f64::EPSILON);
        assert!((level_501.ask_vol).abs() < f64::EPSILON);
    }

    #[test]
    fn footprint_bar_poc() {
        let mut fp = FootprintBar::new(1000, 1.0);

        // Cluster at 100: total = 3 + 2 = 5
        fp.on_trade(&make_trade(1000, 100.5, 3.0, Side::Ask)); // bid_vol=3
        fp.on_trade(&make_trade(1001, 100.3, 2.0, Side::Bid)); // ask_vol=2

        // Cluster at 101: total = 7 + 3 = 10 (this is POC)
        fp.on_trade(&make_trade(1002, 101.5, 7.0, Side::Ask)); // bid_vol=7
        fp.on_trade(&make_trade(1003, 101.2, 3.0, Side::Bid)); // ask_vol=3

        // Cluster at 102: total = 1
        fp.on_trade(&make_trade(1004, 102.1, 1.0, Side::Ask)); // bid_vol=1

        let poc = fp.poc_price().expect("poc");
        assert!((poc - 101.0).abs() < f64::EPSILON);
    }

    #[test]
    fn footprint_bar_total_delta_and_volume() {
        let mut fp = FootprintBar::new(1000, 1.0);

        // Side::Bid (buyer aggressor) -> ask_vol
        fp.on_trade(&make_trade(1000, 100.0, 5.0, Side::Bid));
        // Side::Ask (seller aggressor) -> bid_vol
        fp.on_trade(&make_trade(1001, 100.0, 2.0, Side::Ask));
        // Side::Bid (buyer aggressor) -> ask_vol
        fp.on_trade(&make_trade(1002, 101.0, 3.0, Side::Bid));

        // Total volume = 5 + 2 + 3 = 10
        assert!((fp.total_volume() - 10.0).abs() < f64::EPSILON);
        // Cluster 100: ask_vol=5, bid_vol=2 -> delta = 5-2 = 3
        // Cluster 101: ask_vol=3, bid_vol=0 -> delta = 3-0 = 3
        // Total delta = 3 + 3 = 6
        assert!((fp.total_delta() - 6.0).abs() < f64::EPSILON);
    }

    #[test]
    fn footprint_bar_imbalanced_levels() {
        let mut fp = FootprintBar::new(1000, 1.0);

        // Level 100: Side::Ask(10)->bid_vol=10, Side::Bid(2)->ask_vol=2, ratio=5 (imbalanced)
        fp.on_trade(&make_trade(1000, 100.5, 10.0, Side::Ask));
        fp.on_trade(&make_trade(1001, 100.3, 2.0, Side::Bid));

        // Level 101: Side::Ask(3)->bid_vol=3, Side::Bid(2)->ask_vol=2, ratio=1.5 (NOT imbalanced)
        fp.on_trade(&make_trade(1002, 101.5, 3.0, Side::Ask));
        fp.on_trade(&make_trade(1003, 101.2, 2.0, Side::Bid));

        // Level 102: Side::Bid(5)->ask_vol=5, bid_vol=0, ratio=inf (imbalanced)
        fp.on_trade(&make_trade(1004, 102.5, 5.0, Side::Bid));

        let imbalanced = fp.imbalanced_levels(3.0);
        assert_eq!(imbalanced.len(), 2);
        assert!(imbalanced.contains(&100));
        assert!(imbalanced.contains(&102));
    }

    #[test]
    fn footprint_bar_stacked_imbalances() {
        let mut fp = FootprintBar::new(1000, 1.0);

        // Three consecutive levels with buy imbalance (ratio >= 3):
        // Level 100: ask=9, bid=1 => ratio=9, buy
        fp.levels.insert(
            100,
            FootprintLevel {
                bid_vol: 1.0,
                ask_vol: 9.0,
            },
        );
        // Level 101: ask=6, bid=1 => ratio=6, buy
        fp.levels.insert(
            101,
            FootprintLevel {
                bid_vol: 1.0,
                ask_vol: 6.0,
            },
        );
        // Level 102: ask=12, bid=2 => ratio=6, buy
        fp.levels.insert(
            102,
            FootprintLevel {
                bid_vol: 2.0,
                ask_vol: 12.0,
            },
        );
        // Level 103: balanced
        fp.levels.insert(
            103,
            FootprintLevel {
                bid_vol: 5.0,
                ask_vol: 5.0,
            },
        );
        // Level 104: ask=15, bid=3 => ratio=5, buy
        fp.levels.insert(
            104,
            FootprintLevel {
                bid_vol: 3.0,
                ask_vol: 15.0,
            },
        );

        let stacked = fp.stacked_imbalances(3.0, 3);
        assert_eq!(stacked.len(), 1);
        assert_eq!(stacked[0], (100, 102));
    }

    #[test]
    fn footprint_bar_stacked_imbalances_min_2() {
        let mut fp = FootprintBar::new(1000, 1.0);

        // Level 10: sell imbalance
        fp.levels.insert(
            10,
            FootprintLevel {
                bid_vol: 10.0,
                ask_vol: 1.0,
            },
        );
        // Level 11: sell imbalance
        fp.levels.insert(
            11,
            FootprintLevel {
                bid_vol: 8.0,
                ask_vol: 1.0,
            },
        );
        // Level 12: buy imbalance (breaks the sell run)
        fp.levels.insert(
            12,
            FootprintLevel {
                bid_vol: 1.0,
                ask_vol: 8.0,
            },
        );
        // Level 13: buy imbalance
        fp.levels.insert(
            13,
            FootprintLevel {
                bid_vol: 1.0,
                ask_vol: 10.0,
            },
        );

        let stacked = fp.stacked_imbalances(3.0, 2);
        assert_eq!(stacked.len(), 2);
        assert_eq!(stacked[0], (10, 11));
        assert_eq!(stacked[1], (12, 13));
    }

    #[test]
    fn footprint_bar_no_stacked_below_minimum() {
        let mut fp = FootprintBar::new(1000, 1.0);
        fp.levels.insert(
            10,
            FootprintLevel {
                bid_vol: 1.0,
                ask_vol: 10.0,
            },
        );
        // Gap — level 12, not 11
        fp.levels.insert(
            12,
            FootprintLevel {
                bid_vol: 1.0,
                ask_vol: 10.0,
            },
        );

        let stacked = fp.stacked_imbalances(3.0, 2);
        assert!(stacked.is_empty());
    }

    #[test]
    fn footprint_bar_empty_poc_is_none() {
        let fp = FootprintBar::new(1000, 1.0);
        assert!(fp.poc_price().is_none());
    }

    // ── FootprintEngine tests ──

    #[test]
    fn engine_starts_bar_on_first_trade() {
        let mut engine = FootprintEngine::new(1.0, 100);
        assert!(engine.current_bar().is_none());

        engine.on_trade(&make_trade(1000, 100.0, 1.0, Side::Ask));
        assert!(engine.current_bar().is_some());
    }

    #[test]
    fn engine_on_bar_complete_moves_to_history() {
        let mut engine = FootprintEngine::new(1.0, 100);

        engine.on_trade(&make_trade(1000, 100.0, 1.0, Side::Ask));
        engine.on_trade(&make_trade(1500, 101.0, 2.0, Side::Bid));

        let completed_bar = Bar {
            start_ts: 1000,
            end_ts: 2000,
            ohlc: Ohlc::new(100.0, 101.0, 100.0, 101.0),
            volume: 3.0,
            delta: -1.0,
            vwap: 100.33,
            trade_count: 2,
            bar_type: BarType::Time,
        };

        engine.on_bar_complete(&completed_bar);

        // Current should be cleared.
        assert!(engine.current_bar().is_none());
        // History should have one bar.
        assert_eq!(engine.completed_bars().len(), 1);
        assert_eq!(engine.completed_bars()[0].start_ts, 1000);
        assert_eq!(engine.completed_bars()[0].end_ts, 2000);
    }

    #[test]
    fn engine_evicts_oldest_when_over_max() {
        let mut engine = FootprintEngine::new(1.0, 2);

        let dummy_bar = |ts: i64| Bar {
            start_ts: ts,
            end_ts: ts + 1000,
            ohlc: Ohlc::new(100.0, 101.0, 99.0, 100.5),
            volume: 1.0,
            delta: 0.0,
            vwap: 100.0,
            trade_count: 1,
            bar_type: BarType::Time,
        };

        // Complete 3 bars (max_history=2).
        for i in 0..3 {
            let ts = (i as i64) * 1000;
            engine.on_trade(&make_trade(ts, 100.0, 1.0, Side::Ask));
            engine.on_bar_complete(&dummy_bar(ts));
        }

        assert_eq!(engine.completed_bars().len(), 2);
        // Oldest should be the second bar (index 1*1000=1000).
        assert_eq!(engine.completed_bars()[0].start_ts, 1000);
    }

    #[test]
    fn engine_reset_clears_all() {
        let mut engine = FootprintEngine::new(1.0, 100);
        engine.on_trade(&make_trade(1000, 100.0, 1.0, Side::Ask));
        engine.reset();

        assert!(engine.current_bar().is_none());
        assert!(engine.completed_bars().is_empty());
    }
}
