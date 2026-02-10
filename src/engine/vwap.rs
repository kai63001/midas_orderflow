#![allow(dead_code)]

use crate::types::Trade;

/// Session/anchored VWAP (Volume-Weighted Average Price) tracker.
///
/// Computes VWAP = sum(price * volume) / sum(volume) from the anchor timestamp.
#[derive(Debug, Clone)]
pub struct VwapTracker {
    /// Cumulative sum of price * volume.
    sum_pv: f64,
    /// Cumulative sum of volume.
    sum_v: f64,
    /// Anchor timestamp (ms) — VWAP accumulation starts from this point.
    anchor_ts: i64,
}

impl VwapTracker {
    /// Create a new VWAP tracker anchored at the given timestamp.
    pub fn new(anchor_ts: i64) -> Self {
        Self {
            sum_pv: 0.0,
            sum_v: 0.0,
            anchor_ts,
        }
    }

    /// Process a trade, adding it to the VWAP accumulator.
    ///
    /// Trades with timestamps before the anchor are ignored.
    pub fn on_trade(&mut self, trade: &Trade) {
        if trade.ts < self.anchor_ts {
            return;
        }
        self.sum_pv += trade.price * trade.qty;
        self.sum_v += trade.qty;
    }

    /// Current VWAP value. Returns 0.0 if no volume has been accumulated.
    pub fn value(&self) -> f64 {
        if self.sum_v <= 0.0 {
            return 0.0;
        }
        self.sum_pv / self.sum_v
    }

    /// Reset the VWAP tracker with a new anchor timestamp.
    pub fn reset(&mut self, anchor_ts: i64) {
        self.sum_pv = 0.0;
        self.sum_v = 0.0;
        self.anchor_ts = anchor_ts;
    }

    /// Current anchor timestamp.
    pub fn anchor_ts(&self) -> i64 {
        self.anchor_ts
    }

    /// Total volume accumulated since anchor.
    pub fn total_volume(&self) -> f64 {
        self.sum_v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Side, Trade};

    fn make_trade(ts: i64, price: f64, qty: f64) -> Trade {
        Trade {
            ts,
            price,
            qty,
            side: Side::Ask, // side doesn't affect VWAP
        }
    }

    #[test]
    fn new_tracker_zero_vwap() {
        let tracker = VwapTracker::new(0);
        assert!((tracker.value()).abs() < f64::EPSILON);
    }

    #[test]
    fn single_trade_vwap_equals_price() {
        let mut tracker = VwapTracker::new(0);
        tracker.on_trade(&make_trade(1000, 42_500.0, 5.0));
        assert!((tracker.value() - 42_500.0).abs() < f64::EPSILON);
    }

    #[test]
    fn vwap_two_trades() {
        let mut tracker = VwapTracker::new(0);
        // Trade 1: price=100, qty=10 => pv=1000
        tracker.on_trade(&make_trade(1000, 100.0, 10.0));
        // Trade 2: price=200, qty=10 => pv=2000
        tracker.on_trade(&make_trade(2000, 200.0, 10.0));

        // VWAP = (1000 + 2000) / (10 + 10) = 150
        assert!((tracker.value() - 150.0).abs() < f64::EPSILON);
    }

    #[test]
    fn vwap_weighted_by_volume() {
        let mut tracker = VwapTracker::new(0);
        // Heavily weighted towards 100.
        tracker.on_trade(&make_trade(1000, 100.0, 90.0));
        tracker.on_trade(&make_trade(2000, 200.0, 10.0));

        // VWAP = (9000 + 2000) / (90 + 10) = 11000 / 100 = 110
        assert!((tracker.value() - 110.0).abs() < f64::EPSILON);
    }

    #[test]
    fn trades_before_anchor_ignored() {
        let mut tracker = VwapTracker::new(5000);

        tracker.on_trade(&make_trade(1000, 100.0, 10.0)); // before anchor, ignored
        tracker.on_trade(&make_trade(3000, 200.0, 10.0)); // before anchor, ignored
        assert!((tracker.value()).abs() < f64::EPSILON);

        tracker.on_trade(&make_trade(5000, 150.0, 5.0)); // at anchor, included
        assert!((tracker.value() - 150.0).abs() < f64::EPSILON);
    }

    #[test]
    fn reset_with_new_anchor() {
        let mut tracker = VwapTracker::new(0);
        tracker.on_trade(&make_trade(1000, 100.0, 10.0));
        assert!((tracker.value() - 100.0).abs() < f64::EPSILON);

        tracker.reset(5000);
        assert!((tracker.value()).abs() < f64::EPSILON);
        assert_eq!(tracker.anchor_ts(), 5000);

        tracker.on_trade(&make_trade(6000, 200.0, 5.0));
        assert!((tracker.value() - 200.0).abs() < f64::EPSILON);
    }

    #[test]
    fn total_volume_tracked() {
        let mut tracker = VwapTracker::new(0);
        tracker.on_trade(&make_trade(1000, 100.0, 3.0));
        tracker.on_trade(&make_trade(2000, 200.0, 7.0));
        assert!((tracker.total_volume() - 10.0).abs() < f64::EPSILON);
    }
}
