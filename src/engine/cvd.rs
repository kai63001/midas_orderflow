#![allow(dead_code)]

use crate::types::{Side, Trade};

/// Tracks Cumulative Volume Delta over time.
///
/// CVD is the running sum of signed trade volumes:
/// - Buy aggressor (`Side::Bid`) trades add `+qty`
/// - Sell aggressor (`Side::Ask`) trades add `-qty`
///
/// The convention matches `BarBuilder` delta: `Side::Bid` (buyer is aggressor) is positive.
///
/// The history stores `(timestamp_ms, cumulative_value)` pairs.
#[derive(Debug, Clone)]
pub struct CvdTracker {
    /// Current cumulative delta value.
    cumulative_delta: f64,
    /// History of (timestamp, cumulative_delta) for charting.
    history: Vec<(i64, f64)>,
    /// Maximum history entries to retain. 0 = unlimited.
    max_history: usize,
}

impl CvdTracker {
    /// Create a new CVD tracker.
    ///
    /// * `max_history` — maximum number of historical points to retain (0 = unlimited).
    pub fn new(max_history: usize) -> Self {
        Self {
            cumulative_delta: 0.0,
            history: Vec::new(),
            max_history,
        }
    }

    /// Process an incoming trade, updating the cumulative delta.
    pub fn on_trade(&mut self, trade: &Trade) {
        let signed_qty = match trade.side {
            Side::Bid => trade.qty,
            Side::Ask => -trade.qty,
        };
        self.cumulative_delta += signed_qty;
        self.history.push((trade.ts, self.cumulative_delta));

        // Evict oldest entries if over limit.
        if self.max_history > 0 && self.history.len() > self.max_history {
            let excess = self.history.len() - self.max_history;
            self.history.drain(..excess);
        }
    }

    /// Current cumulative delta value.
    pub fn current(&self) -> f64 {
        self.cumulative_delta
    }

    /// Full history of (timestamp, cumulative_delta) pairs.
    pub fn history(&self) -> &[(i64, f64)] {
        &self.history
    }

    /// Linear slope of CVD over the last `window` data points.
    ///
    /// Uses simple linear regression: slope = (N * sum(xy) - sum(x)*sum(y)) / (N * sum(x^2) - (sum(x))^2)
    /// where x = index (0..N-1) and y = cumulative delta values.
    ///
    /// Returns 0.0 if insufficient data (fewer than 2 points).
    pub fn slope(&self, window: usize) -> f64 {
        let n = self.history.len().min(window);
        if n < 2 {
            return 0.0;
        }

        let start = self.history.len() - n;
        let points = &self.history[start..];

        // Use indices 0..n-1 as x values to avoid large timestamp magnitudes.
        let n_f = n as f64;
        let mut sum_x: f64 = 0.0;
        let mut sum_y: f64 = 0.0;
        let mut sum_xy: f64 = 0.0;
        let mut sum_x2: f64 = 0.0;

        for (i, &(_, y)) in points.iter().enumerate() {
            let x = i as f64;
            sum_x += x;
            sum_y += y;
            sum_xy += x * y;
            sum_x2 += x * x;
        }

        let denom = n_f * sum_x2 - sum_x * sum_x;
        if denom.abs() < f64::EPSILON {
            return 0.0;
        }

        (n_f * sum_xy - sum_x * sum_y) / denom
    }

    /// Reset the tracker to its initial state.
    pub fn reset(&mut self) {
        self.cumulative_delta = 0.0;
        self.history.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Side, Trade};

    fn make_trade(ts: i64, price: f64, qty: f64, side: Side) -> Trade {
        Trade {
            ts,
            price,
            qty,
            side,
        }
    }

    #[test]
    fn new_tracker_starts_at_zero() {
        let tracker = CvdTracker::new(0);
        assert!((tracker.current()).abs() < f64::EPSILON);
        assert!(tracker.history().is_empty());
    }

    #[test]
    fn buy_trade_increases_cvd() {
        let mut tracker = CvdTracker::new(0);
        // Side::Bid = buyer aggressor = positive delta
        tracker.on_trade(&make_trade(1000, 100.0, 5.0, Side::Bid));
        assert!((tracker.current() - 5.0).abs() < f64::EPSILON);
    }

    #[test]
    fn sell_trade_decreases_cvd() {
        let mut tracker = CvdTracker::new(0);
        // Side::Ask = seller aggressor = negative delta
        tracker.on_trade(&make_trade(1000, 100.0, 3.0, Side::Ask));
        assert!((tracker.current() - (-3.0)).abs() < f64::EPSILON);
    }

    #[test]
    fn cumulative_across_multiple_trades() {
        let mut tracker = CvdTracker::new(0);

        tracker.on_trade(&make_trade(1000, 100.0, 10.0, Side::Bid)); // +10
        tracker.on_trade(&make_trade(2000, 100.0, 3.0, Side::Ask)); // -3
        tracker.on_trade(&make_trade(3000, 100.0, 5.0, Side::Bid)); // +5
        tracker.on_trade(&make_trade(4000, 100.0, 2.0, Side::Ask)); // -2

        // 10 - 3 + 5 - 2 = 10
        assert!((tracker.current() - 10.0).abs() < f64::EPSILON);
        assert_eq!(tracker.history().len(), 4);
    }

    #[test]
    fn history_records_timestamps() {
        let mut tracker = CvdTracker::new(0);
        tracker.on_trade(&make_trade(1000, 100.0, 1.0, Side::Bid)); // +1
        tracker.on_trade(&make_trade(2000, 100.0, 2.0, Side::Ask)); // -2

        let hist = tracker.history();
        assert_eq!(hist[0].0, 1000);
        assert!((hist[0].1 - 1.0).abs() < f64::EPSILON);
        assert_eq!(hist[1].0, 2000);
        assert!((hist[1].1 - (-1.0)).abs() < f64::EPSILON);
    }

    #[test]
    fn max_history_evicts_oldest() {
        let mut tracker = CvdTracker::new(3);

        for i in 0..5 {
            tracker.on_trade(&make_trade(i * 1000, 100.0, 1.0, Side::Bid));
        }

        assert_eq!(tracker.history().len(), 3);
        // Oldest remaining should be ts=2000.
        assert_eq!(tracker.history()[0].0, 2000);
    }

    #[test]
    fn slope_flat_line() {
        let mut tracker = CvdTracker::new(0);

        // All buys of 1.0 => CVD increases by 1 each time.
        // CVD: 1, 2, 3, 4, 5
        for i in 0..5 {
            tracker.on_trade(&make_trade(i * 1000, 100.0, 1.0, Side::Bid));
        }

        let slope = tracker.slope(5);
        // y = 1, 2, 3, 4, 5 with x = 0, 1, 2, 3, 4
        // slope should be 1.0
        assert!((slope - 1.0).abs() < 1e-9);
    }

    #[test]
    fn slope_negative() {
        let mut tracker = CvdTracker::new(0);

        // All sells of 2.0 => CVD decreases by 2 each time.
        // CVD: -2, -4, -6, -8
        for i in 0..4 {
            tracker.on_trade(&make_trade(i * 1000, 100.0, 2.0, Side::Ask));
        }

        let slope = tracker.slope(4);
        assert!((slope - (-2.0)).abs() < 1e-9);
    }

    #[test]
    fn slope_insufficient_data() {
        let tracker = CvdTracker::new(0);
        assert!((tracker.slope(10)).abs() < f64::EPSILON);

        let mut tracker2 = CvdTracker::new(0);
        tracker2.on_trade(&make_trade(1000, 100.0, 1.0, Side::Bid));
        assert!((tracker2.slope(10)).abs() < f64::EPSILON);
    }

    #[test]
    fn slope_window_smaller_than_history() {
        let mut tracker = CvdTracker::new(0);

        // CVD: 1, 2, 3, 4, 5, 6, 7, 8, 9, 10
        for i in 0..10 {
            tracker.on_trade(&make_trade(i * 1000, 100.0, 1.0, Side::Bid));
        }

        // Slope of last 3 points (8, 9, 10) => still 1.0
        let slope = tracker.slope(3);
        assert!((slope - 1.0).abs() < 1e-9);
    }

    #[test]
    fn reset_clears_all() {
        let mut tracker = CvdTracker::new(0);
        tracker.on_trade(&make_trade(1000, 100.0, 5.0, Side::Bid));
        tracker.reset();

        assert!((tracker.current()).abs() < f64::EPSILON);
        assert!(tracker.history().is_empty());
    }
}
