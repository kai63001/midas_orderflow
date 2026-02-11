#![allow(dead_code)]

use std::sync::atomic::{AtomicU64, Ordering};

use crate::config::{GuardrailConfig, SignalThresholds, Timeframe};
use crate::signals::evaluators::breakout_accept::BreakoutAcceptEvaluator;
use crate::signals::evaluators::sweep_reclaim::SweepReclaimEvaluator;
use crate::signals::evaluators::trend_pullback::TrendPullbackEvaluator;
use crate::signals::evaluators::va_edge_reversal::VaEdgeReversalEvaluator;
use crate::signals::evaluators::{SignalContext, SignalEvaluator};
use crate::signals::guardrails::{GuardrailEnforcer, GuardrailResult};
use crate::signals::regime::{Playbook, Regime, RegimeDetector};
use crate::signals::signal_types::Signal;
use crate::types::Bar;

static NEXT_SIGNAL_ID: AtomicU64 = AtomicU64::new(1);

/// Maximum number of active (non-expired) signals to retain.
const MAX_ACTIVE_SIGNALS: usize = 100;

/// Signals older than this are expired (30 minutes).
const SIGNAL_EXPIRY_MS: i64 = 30 * 60 * 1000;

/// Orchestrates signal evaluation: regime detection, evaluators, guardrails, and active signals.
pub struct SignalManager {
    regime_detector: RegimeDetector,
    evaluators: Vec<Box<dyn SignalEvaluator + Send>>,
    guardrails: GuardrailEnforcer,
    active_signals: Vec<Signal>,
    current_regime: Regime,
    /// Counter for periodic cleanup.
    bar_count: u64,
}

impl SignalManager {
    pub fn new(guardrail_config: GuardrailConfig) -> Self {
        let evaluators: Vec<Box<dyn SignalEvaluator + Send>> = vec![
            Box::new(TrendPullbackEvaluator),
            Box::new(VaEdgeReversalEvaluator),
            Box::new(SweepReclaimEvaluator),
            Box::new(BreakoutAcceptEvaluator),
        ];

        Self {
            regime_detector: RegimeDetector::new(6),
            evaluators,
            guardrails: GuardrailEnforcer::new(guardrail_config),
            active_signals: Vec::new(),
            current_regime: Regime::Balanced,
            bar_count: 0,
        }
    }

    /// Evaluate signals on M5 bar completion. Returns newly added signals.
    pub fn evaluate_on_bar_complete(
        &mut self,
        bars_5m: &[Bar],
        bars_1h: &[Bar],
        cvd_current: f64,
        cvd_slope: f64,
        vwap: f64,
        liquidity_levels: &[(f64, f64)],
        tick_size: f64,
        now_ts: i64,
        symbol: &str,
        thresholds: &SignalThresholds,
    ) -> Vec<Signal> {
        self.bar_count += 1;

        // Expire old signals.
        for sig in &mut self.active_signals {
            if now_ts - sig.created_ts > SIGNAL_EXPIRY_MS {
                sig.expired = true;
            }
        }
        self.active_signals.retain(|s| !s.expired);

        // Detect regime from 1H bars.
        self.current_regime = self.regime_detector.detect(bars_1h);

        // Get threshold for current regime.
        let threshold = match self.current_regime.playbook() {
            Playbook::MeanReversion => thresholds.mean_reversion,
            Playbook::TrendRide => thresholds.trend_ride,
            Playbook::Chaos => thresholds.chaos,
        };

        let ctx = SignalContext {
            regime: self.current_regime,
            bars_5m,
            bars_1h,
            cvd_current,
            cvd_slope,
            vwap,
            tick_size,
            now_ts,
            liquidity_levels,
        };

        let mut new_signals = Vec::new();

        for evaluator in &self.evaluators {
            if let Some(mut signal) = evaluator.evaluate(&ctx) {
                // Check threshold.
                if signal.total_score() < threshold {
                    continue;
                }

                // Check guardrails.
                let tick_index = (signal.anchor_price / tick_size).round() as i64;
                match self.guardrails.is_allowed(symbol, tick_index, now_ts) {
                    GuardrailResult::Allowed => {
                        signal.id = NEXT_SIGNAL_ID.fetch_add(1, Ordering::Relaxed);
                        signal.created_ts = now_ts;
                        self.guardrails.record_signal(symbol, tick_index, now_ts);
                        new_signals.push(signal);
                    }
                    GuardrailResult::Blocked(_reason) => {
                        // Signal blocked by guardrails.
                    }
                }
            }
        }

        self.active_signals.extend(new_signals.clone());
        if self.active_signals.len() > MAX_ACTIVE_SIGNALS {
            let excess = self.active_signals.len() - MAX_ACTIVE_SIGNALS;
            self.active_signals.drain(..excess);
        }

        // Periodic guardrail cleanup.
        if self.bar_count % 10 == 0 {
            self.guardrails.cleanup(now_ts);
        }

        new_signals
    }

    /// Notify of data quality issue — pauses signal generation.
    pub fn on_data_quality_issue(&mut self, now_ts: i64) {
        self.guardrails.on_data_quality_issue(now_ts);
    }

    /// Get all active (non-expired) signals.
    pub fn active_signals(&self) -> &[Signal] {
        &self.active_signals
    }

    /// Get the currently detected regime.
    pub fn current_regime(&self) -> Regime {
        self.current_regime
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BarType, Ohlc};

    fn make_bar(start_ts: i64, open: f64, high: f64, low: f64, close: f64) -> Bar {
        Bar {
            start_ts,
            end_ts: start_ts + 300_000,
            ohlc: Ohlc::new(open, high, low, close),
            volume: 100.0,
            delta: 0.0,
            vwap: (high + low) / 2.0,
            trade_count: 10,
            bar_type: BarType::Time,
        }
    }

    #[test]
    fn signal_manager_creation() {
        let mgr = SignalManager::new(GuardrailConfig::default());
        assert!(mgr.active_signals().is_empty());
        assert_eq!(mgr.current_regime(), Regime::Balanced);
    }

    #[test]
    fn signal_expiry() {
        let mut mgr = SignalManager::new(GuardrailConfig::default());
        let bars_5m: Vec<Bar> = (0..10)
            .map(|i| make_bar(i * 300_000, 100.0 + i as f64, 105.0 + i as f64, 95.0, 102.0))
            .collect();
        let bars_1h: Vec<Bar> = (0..3)
            .map(|i| make_bar(i * 3_600_000, 100.0, 105.0, 95.0, 102.0))
            .collect();

        // Evaluate to potentially get signals.
        let ts1 = 1_700_000_000_000;
        let _ = mgr.evaluate_on_bar_complete(
            &bars_5m,
            &bars_1h,
            0.0,
            0.0,
            100.0,
            &[(99.0, 80.0), (105.0, 70.0)],
            0.10,
            ts1,
            "BTCUSDT",
            &SignalThresholds::default(),
        );

        // Evaluate again much later — old signals should expire.
        let ts2 = ts1 + SIGNAL_EXPIRY_MS + 1000;
        mgr.evaluate_on_bar_complete(
            &bars_5m,
            &bars_1h,
            0.0,
            0.0,
            100.0,
            &[(99.0, 80.0), (105.0, 70.0)],
            0.10,
            ts2,
            "BTCUSDT",
            &SignalThresholds::default(),
        );

        // All signals from ts1 should be expired and removed.
        for sig in mgr.active_signals() {
            assert!(sig.created_ts >= ts2 - SIGNAL_EXPIRY_MS);
        }
    }
}
