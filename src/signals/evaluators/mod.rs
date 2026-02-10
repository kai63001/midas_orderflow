#![allow(dead_code)]

pub mod breakout_accept;
pub mod sweep_reclaim;
pub mod trend_pullback;
pub mod va_edge_reversal;

use crate::types::Bar;

use super::regime::Regime;
use super::signal_types::Signal;

/// Context provided to signal evaluators.
pub struct SignalContext<'a> {
    pub regime: Regime,
    pub bars_5m: &'a [Bar],
    pub bars_1h: &'a [Bar],
    pub cvd_current: f64,
    pub cvd_slope: f64,
    pub vwap: f64,
    pub tick_size: f64,
    pub now_ts: i64,
    pub liquidity_levels: &'a [(f64, f64)], // (price, strength_score)
}

/// Trait for signal evaluators.
pub trait SignalEvaluator {
    fn evaluate(&self, ctx: &SignalContext<'_>) -> Option<Signal>;
    fn name(&self) -> &'static str;
}
