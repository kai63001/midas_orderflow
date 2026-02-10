#![allow(dead_code)]

use crate::types::{Bar, BarType, Ohlc, Side, Trade};

/// Configuration for the bar builder.
#[derive(Debug, Clone)]
pub struct BarBuilderConfig {
    /// Type of bar to build.
    pub bar_type: BarType,
    /// For TIME bars: interval in milliseconds.
    pub time_interval_ms: i64,
    /// For TICK bars: number of trades per bar.
    pub tick_count: u64,
    /// For RANGE bars: range in ticks (number of tick increments).
    pub range_ticks: f64,
    /// Tick size of the instrument.
    pub tick_size: f64,
}

/// Internal state for a bar currently being built.
#[derive(Debug, Clone)]
pub struct BarState {
    /// Start timestamp (ms) of this bar.
    pub start_ts: i64,
    /// Latest timestamp seen.
    pub latest_ts: i64,
    /// Open price.
    pub open: f64,
    /// Highest price so far.
    pub high: f64,
    /// Lowest price so far.
    pub low: f64,
    /// Most recent price.
    pub close: f64,
    /// Total volume accumulated.
    pub volume: f64,
    /// Delta: buy volume - sell volume.
    pub delta: f64,
    /// VWAP accumulator: sum of price * quantity.
    pub sum_pv: f64,
    /// VWAP accumulator: sum of quantity.
    pub sum_v: f64,
    /// Number of trades in this bar.
    pub trade_count: u64,
}

impl BarState {
    /// Create a new `BarState` initialized from the first trade.
    fn new(trade: &Trade) -> Self {
        let signed_qty = match trade.side {
            Side::Bid => trade.qty,
            Side::Ask => -trade.qty,
        };
        Self {
            start_ts: trade.ts,
            latest_ts: trade.ts,
            open: trade.price,
            high: trade.price,
            low: trade.price,
            close: trade.price,
            volume: trade.qty,
            delta: signed_qty,
            sum_pv: trade.price * trade.qty,
            sum_v: trade.qty,
            trade_count: 1,
        }
    }

    /// Update the bar state with a new trade (does NOT check for bar completion).
    fn update(&mut self, trade: &Trade) {
        self.latest_ts = trade.ts;
        if trade.price > self.high {
            self.high = trade.price;
        }
        if trade.price < self.low {
            self.low = trade.price;
        }
        self.close = trade.price;
        self.volume += trade.qty;
        self.delta += match trade.side {
            Side::Bid => trade.qty,
            Side::Ask => -trade.qty,
        };
        self.sum_pv += trade.price * trade.qty;
        self.sum_v += trade.qty;
        self.trade_count += 1;
    }

    /// Convert the current state into a completed `Bar`.
    fn to_bar(&self, bar_type: BarType) -> Bar {
        let vwap = if self.sum_v > 0.0 {
            self.sum_pv / self.sum_v
        } else {
            self.close
        };
        Bar {
            start_ts: self.start_ts,
            end_ts: self.latest_ts,
            ohlc: Ohlc::new(self.open, self.high, self.low, self.close),
            volume: self.volume,
            delta: self.delta,
            vwap,
            trade_count: self.trade_count,
            bar_type,
        }
    }
}

/// Builds bars (TIME / TICK / RANGE) from a stream of trades.
///
/// Call `on_trade()` for every incoming trade. When a bar boundary is crossed,
/// the completed `Bar` is returned. The builder then starts a new bar from
/// the trade that triggered the completion.
#[derive(Debug, Clone)]
pub struct BarBuilder {
    config: BarBuilderConfig,
    /// In-progress bar state (None until the first trade arrives).
    state: Option<BarState>,
}

impl BarBuilder {
    /// Create a new `BarBuilder` with the given configuration.
    pub fn new(config: BarBuilderConfig) -> Self {
        Self {
            config,
            state: None,
        }
    }

    /// Get the current in-progress bar as a `Bar`, if one is being built.
    pub fn current_bar(&self) -> Option<Bar> {
        self.state.as_ref().map(|s| s.to_bar(self.config.bar_type))
    }

    /// Process an incoming trade. Returns `Some(Bar)` if a bar was completed.
    ///
    /// For TIME bars, the trade that causes `ts >= start + interval` closes the bar.
    /// For TICK bars, the trade that reaches `trade_count == tick_count` closes the bar.
    /// For RANGE bars, the trade that causes `high - low >= range_ticks * tick_size` closes the bar.
    pub fn on_trade(&mut self, trade: &Trade) -> Option<Bar> {
        if self.state.is_none() {
            // First trade ever: start a new bar, never completes immediately.
            let mut new_state = BarState::new(trade);
            // For TIME bars, align start_ts to interval boundary.
            if self.config.bar_type == BarType::Time && self.config.time_interval_ms > 0 {
                new_state.start_ts =
                    (trade.ts / self.config.time_interval_ms) * self.config.time_interval_ms;
            }
            self.state = Some(new_state);
            return None;
        }

        match self.config.bar_type {
            BarType::Time => self.on_trade_time(trade),
            BarType::Tick => self.on_trade_tick(trade),
            BarType::Range => self.on_trade_range(trade),
        }
    }

    /// Handle TIME bar logic.
    fn on_trade_time(&mut self, trade: &Trade) -> Option<Bar> {
        let interval = self.config.time_interval_ms;

        if interval <= 0 {
            // Degenerate config — just accumulate.
            if let Some(s) = self.state.as_mut() {
                s.update(trade);
            }
            return None;
        }

        // Check whether this trade crosses the bar boundary.
        let start_ts = match self.state.as_ref() {
            Some(s) => s.start_ts,
            None => return None,
        };

        if trade.ts >= start_ts + interval {
            // Bar completed. Finalize current bar and start a new one.
            let completed = self.state.as_ref().map(|s| s.to_bar(BarType::Time));
            let mut new_state = BarState::new(trade);
            // Align new bar start to the next interval boundary.
            new_state.start_ts = (trade.ts / interval) * interval;
            self.state = Some(new_state);
            completed
        } else {
            // Still within current bar interval.
            if let Some(s) = self.state.as_mut() {
                s.update(trade);
            }
            None
        }
    }

    /// Handle TICK bar logic.
    fn on_trade_tick(&mut self, trade: &Trade) -> Option<Bar> {
        self.state.as_ref()?;

        // Update the state with the new trade.
        self.state.as_mut().expect("checked above").update(trade);

        // Check if the bar is complete.
        let is_complete = self
            .state
            .as_ref()
            .map(|s| s.trade_count >= self.config.tick_count)
            .unwrap_or(false);

        if is_complete {
            let completed = self.state.as_ref().map(|s| s.to_bar(BarType::Tick));
            self.state = None; // Next trade starts a fresh bar.
            completed
        } else {
            None
        }
    }

    /// Handle RANGE bar logic.
    fn on_trade_range(&mut self, trade: &Trade) -> Option<Bar> {
        self.state.as_ref()?;

        // Update the state with the new trade.
        self.state.as_mut().expect("checked above").update(trade);

        // Check if the range limit has been reached.
        let range_limit = self.config.range_ticks * self.config.tick_size;
        let is_complete = self
            .state
            .as_ref()
            .map(|s| (s.high - s.low) >= range_limit)
            .unwrap_or(false);

        if is_complete {
            let completed = self.state.as_ref().map(|s| s.to_bar(BarType::Range));
            self.state = None; // Next trade starts fresh.
            completed
        } else {
            None
        }
    }

    /// Reset the builder, discarding any in-progress bar.
    pub fn reset(&mut self) {
        self.state = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Side;

    fn make_trade(ts: i64, price: f64, qty: f64, side: Side) -> Trade {
        Trade {
            ts,
            price,
            qty,
            side,
        }
    }

    // ── TIME bars ──

    #[test]
    fn time_bar_first_trade_no_completion() {
        let config = BarBuilderConfig {
            bar_type: BarType::Time,
            time_interval_ms: 60_000,
            tick_count: 0,
            range_ticks: 0.0,
            tick_size: 0.1,
        };
        let mut builder = BarBuilder::new(config);

        let trade = make_trade(1_700_000_000_000, 42_500.0, 1.0, Side::Bid);
        assert!(builder.on_trade(&trade).is_none());
        assert!(builder.current_bar().is_some());
    }

    #[test]
    fn time_bar_completes_at_boundary() {
        let config = BarBuilderConfig {
            bar_type: BarType::Time,
            time_interval_ms: 60_000, // 1 minute
            tick_count: 0,
            range_ticks: 0.0,
            tick_size: 0.1,
        };
        let mut builder = BarBuilder::new(config);

        // First trade at t=0ms of a minute boundary.
        let t0 = 1_700_000_000_000; // assume aligned
        let aligned = (t0 / 60_000) * 60_000;
        let trade1 = make_trade(aligned + 100, 42_500.0, 1.0, Side::Bid);
        assert!(builder.on_trade(&trade1).is_none());

        // Trade within same bar.
        let trade2 = make_trade(aligned + 30_000, 42_510.0, 2.0, Side::Ask);
        assert!(builder.on_trade(&trade2).is_none());

        // Trade that crosses the boundary.
        let trade3 = make_trade(aligned + 60_000, 42_505.0, 0.5, Side::Bid);
        let bar = builder.on_trade(&trade3).expect("should complete bar");

        assert_eq!(bar.bar_type, BarType::Time);
        assert!((bar.ohlc.open - 42_500.0).abs() < f64::EPSILON);
        assert!((bar.ohlc.high - 42_510.0).abs() < f64::EPSILON);
        assert!((bar.ohlc.low - 42_500.0).abs() < f64::EPSILON);
        assert!((bar.ohlc.close - 42_510.0).abs() < f64::EPSILON);
        assert_eq!(bar.trade_count, 2);
        assert!((bar.volume - 3.0).abs() < f64::EPSILON);
        // Delta: +1.0 (bid) + (-2.0) (ask) = -1.0
        assert!((bar.delta - (-1.0)).abs() < f64::EPSILON);
    }

    #[test]
    fn time_bar_vwap_calculation() {
        let config = BarBuilderConfig {
            bar_type: BarType::Time,
            time_interval_ms: 60_000,
            tick_count: 0,
            range_ticks: 0.0,
            tick_size: 0.1,
        };
        let mut builder = BarBuilder::new(config);

        let base = (1_700_000_000_000_i64 / 60_000) * 60_000;
        builder.on_trade(&make_trade(base + 100, 100.0, 10.0, Side::Bid));
        builder.on_trade(&make_trade(base + 200, 200.0, 10.0, Side::Ask));

        // Complete the bar.
        let bar = builder
            .on_trade(&make_trade(base + 60_000, 150.0, 5.0, Side::Bid))
            .expect("bar");

        // VWAP = (100*10 + 200*10) / (10+10) = 3000/20 = 150.0
        assert!((bar.vwap - 150.0).abs() < f64::EPSILON);
    }

    #[test]
    fn time_bar_start_ts_aligned() {
        let config = BarBuilderConfig {
            bar_type: BarType::Time,
            time_interval_ms: 300_000, // 5 min
            tick_count: 0,
            range_ticks: 0.0,
            tick_size: 0.1,
        };
        let mut builder = BarBuilder::new(config);

        // Trade not at an exact boundary.
        let ts = 1_700_000_000_123;
        builder.on_trade(&make_trade(ts, 42_500.0, 1.0, Side::Bid));

        let state = builder.current_bar().expect("bar in progress");
        let expected_start = (ts / 300_000) * 300_000;
        assert_eq!(state.start_ts, expected_start);
    }

    // ── TICK bars ──

    #[test]
    fn tick_bar_completes_after_n_trades() {
        let config = BarBuilderConfig {
            bar_type: BarType::Tick,
            time_interval_ms: 0,
            tick_count: 3,
            range_ticks: 0.0,
            tick_size: 0.1,
        };
        let mut builder = BarBuilder::new(config);

        // Trade 1: starts bar (trade_count=1 in BarState::new).
        assert!(
            builder
                .on_trade(&make_trade(1000, 100.0, 1.0, Side::Bid))
                .is_none()
        );
        // Trade 2: update increments to 2.
        assert!(
            builder
                .on_trade(&make_trade(2000, 101.0, 1.0, Side::Ask))
                .is_none()
        );
        // Trade 3: update increments to 3 → completes.
        let bar = builder
            .on_trade(&make_trade(3000, 102.0, 1.0, Side::Bid))
            .expect("tick bar should complete");

        assert_eq!(bar.bar_type, BarType::Tick);
        assert_eq!(bar.trade_count, 3);
        assert!((bar.ohlc.open - 100.0).abs() < f64::EPSILON);
        assert!((bar.ohlc.close - 102.0).abs() < f64::EPSILON);
        assert!((bar.ohlc.high - 102.0).abs() < f64::EPSILON);
        assert!((bar.ohlc.low - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn tick_bar_resets_after_completion() {
        let config = BarBuilderConfig {
            bar_type: BarType::Tick,
            time_interval_ms: 0,
            tick_count: 2,
            range_ticks: 0.0,
            tick_size: 0.1,
        };
        let mut builder = BarBuilder::new(config);

        // First bar: 2 trades.
        builder.on_trade(&make_trade(1000, 100.0, 1.0, Side::Bid));
        let bar1 = builder
            .on_trade(&make_trade(2000, 101.0, 1.0, Side::Ask))
            .expect("first tick bar");
        assert_eq!(bar1.trade_count, 2);

        // State should be cleared.
        assert!(builder.current_bar().is_none());

        // Next trade starts a new bar.
        assert!(
            builder
                .on_trade(&make_trade(3000, 102.0, 1.0, Side::Bid))
                .is_none()
        );
        assert!(builder.current_bar().is_some());
        assert_eq!(builder.current_bar().expect("bar").trade_count, 1);
    }

    // ── RANGE bars ──

    #[test]
    fn range_bar_completes_when_range_exceeded() {
        let config = BarBuilderConfig {
            bar_type: BarType::Range,
            time_interval_ms: 0,
            tick_count: 0,
            range_ticks: 10.0, // 10 * 0.1 = $1.0 range
            tick_size: 0.1,
        };
        let mut builder = BarBuilder::new(config);

        // Start at 100.0.
        builder.on_trade(&make_trade(1000, 100.0, 1.0, Side::Bid));
        // Move up but not enough.
        assert!(
            builder
                .on_trade(&make_trade(2000, 100.5, 1.0, Side::Bid))
                .is_none()
        );
        // Move to 101.0 => range = 101.0 - 100.0 = 1.0 >= 10 * 0.1 = 1.0.
        let bar = builder
            .on_trade(&make_trade(3000, 101.0, 1.0, Side::Ask))
            .expect("range bar should complete");

        assert_eq!(bar.bar_type, BarType::Range);
        assert!((bar.ohlc.high - 101.0).abs() < f64::EPSILON);
        assert!((bar.ohlc.low - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn range_bar_downward_move() {
        let config = BarBuilderConfig {
            bar_type: BarType::Range,
            time_interval_ms: 0,
            tick_count: 0,
            range_ticks: 5.0,
            tick_size: 1.0, // range limit = 5.0
        };
        let mut builder = BarBuilder::new(config);

        builder.on_trade(&make_trade(1000, 50.0, 1.0, Side::Bid));
        assert!(
            builder
                .on_trade(&make_trade(2000, 48.0, 1.0, Side::Ask))
                .is_none()
        );
        // 50 - 45 = 5.0 >= 5*1.0 = 5.0
        let bar = builder
            .on_trade(&make_trade(3000, 45.0, 1.0, Side::Ask))
            .expect("range bar");

        assert!((bar.ohlc.high - 50.0).abs() < f64::EPSILON);
        assert!((bar.ohlc.low - 45.0).abs() < f64::EPSILON);
    }

    // ── General ──

    #[test]
    fn reset_clears_state() {
        let config = BarBuilderConfig {
            bar_type: BarType::Tick,
            time_interval_ms: 0,
            tick_count: 10,
            range_ticks: 0.0,
            tick_size: 0.1,
        };
        let mut builder = BarBuilder::new(config);

        builder.on_trade(&make_trade(1000, 100.0, 1.0, Side::Bid));
        assert!(builder.current_bar().is_some());

        builder.reset();
        assert!(builder.current_bar().is_none());
    }

    #[test]
    fn bar_state_delta_accumulation() {
        let config = BarBuilderConfig {
            bar_type: BarType::Tick,
            time_interval_ms: 0,
            tick_count: 4,
            range_ticks: 0.0,
            tick_size: 0.1,
        };
        let mut builder = BarBuilder::new(config);

        builder.on_trade(&make_trade(1000, 100.0, 2.0, Side::Bid)); // +2
        builder.on_trade(&make_trade(2000, 101.0, 3.0, Side::Ask)); // -3
        builder.on_trade(&make_trade(3000, 100.5, 1.0, Side::Bid)); // +1
        let bar = builder
            .on_trade(&make_trade(4000, 100.2, 0.5, Side::Ask)) // -0.5
            .expect("tick bar");

        // Delta = 2 - 3 + 1 - 0.5 = -0.5
        assert!((bar.delta - (-0.5)).abs() < f64::EPSILON);
        // Volume = 2 + 3 + 1 + 0.5 = 6.5
        assert!((bar.volume - 6.5).abs() < f64::EPSILON);
    }

    #[test]
    fn multiple_time_bars_in_sequence() {
        let config = BarBuilderConfig {
            bar_type: BarType::Time,
            time_interval_ms: 1000, // 1 second bars
            tick_count: 0,
            range_ticks: 0.0,
            tick_size: 0.1,
        };
        let mut builder = BarBuilder::new(config);

        // Bar 1: 0–999ms.
        assert!(
            builder
                .on_trade(&make_trade(0, 100.0, 1.0, Side::Bid))
                .is_none()
        );
        assert!(
            builder
                .on_trade(&make_trade(500, 101.0, 1.0, Side::Ask))
                .is_none()
        );

        // Bar 1 closes at ts=1000.
        let bar1 = builder
            .on_trade(&make_trade(1000, 102.0, 1.0, Side::Bid))
            .expect("bar1");
        assert_eq!(bar1.trade_count, 2);

        // Continue accumulating in bar 2.
        assert!(
            builder
                .on_trade(&make_trade(1500, 103.0, 1.0, Side::Ask))
                .is_none()
        );

        // Bar 2 closes.
        let bar2 = builder
            .on_trade(&make_trade(2000, 104.0, 1.0, Side::Bid))
            .expect("bar2");
        assert_eq!(bar2.trade_count, 2);
    }
}
