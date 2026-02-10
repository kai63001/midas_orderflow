#![allow(dead_code)]

use crate::signals::regime::Regime;
use crate::signals::scoring::ScoreBreakdown;
use crate::signals::signal_types::{Signal, SignalDirection, SignalType};

use super::{SignalContext, SignalEvaluator};

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(30000);

/// Breakout + Acceptance: price breaks a key level, closes beyond it, and holds on retest.
pub struct BreakoutAcceptEvaluator;

impl SignalEvaluator for BreakoutAcceptEvaluator {
    fn name(&self) -> &'static str {
        "Breakout + Acceptance"
    }

    fn evaluate(&self, ctx: &SignalContext<'_>) -> Option<Signal> {
        // Works in trend or balanced regimes
        if ctx.regime == Regime::HighVolChaos {
            return None;
        }

        let bars = ctx.bars_5m;
        if bars.len() < 4 {
            return None;
        }

        let last = &bars[bars.len() - 1];
        let prev = &bars[bars.len() - 2];
        let prev2 = &bars[bars.len() - 3];

        for &(level_price, strength) in ctx.liquidity_levels.iter() {
            if strength < 40.0 {
                continue;
            }

            // Long breakout: prev2 was below, prev broke above and closed above, last retests and holds
            let long_breakout = prev2.ohlc.close < level_price
                && prev.ohlc.close > level_price
                && last.ohlc.low >= level_price - ctx.tick_size * 3.0
                && last.ohlc.close > level_price;

            // Short breakout: prev2 was above, prev broke below and closed below, last retests and holds
            let short_breakout = prev2.ohlc.close > level_price
                && prev.ohlc.close < level_price
                && last.ohlc.high <= level_price + ctx.tick_size * 3.0
                && last.ohlc.close < level_price;

            if !long_breakout && !short_breakout {
                continue;
            }

            let direction = if long_breakout {
                SignalDirection::Long
            } else {
                SignalDirection::Short
            };

            let mut why = Vec::new();

            // Context
            why.push(format!("Regime: {}", ctx.regime));
            let context_score: u8 = match ctx.regime {
                Regime::TrendUp if direction == SignalDirection::Long => 28,
                Regime::TrendDown if direction == SignalDirection::Short => 28,
                Regime::Balanced => 18,
                _ => 12,
            };

            // Location
            why.push(format!(
                "Breakout of level {:.2} (strength: {:.0})",
                level_price, strength
            ));
            let location_score = (strength * 0.25).min(25.0) as u8;

            // Trigger
            why.push("Close beyond level + retest held".into());
            let mut trigger_score: u8 = 25;

            // Volume confirmation
            if last.volume > prev.volume * 0.8 {
                trigger_score = trigger_score.saturating_add(5);
                why.push("Volume sustained on retest".into());
            }

            // CVD
            let cvd_confirms = match direction {
                SignalDirection::Long => ctx.cvd_slope > 0.0,
                SignalDirection::Short => ctx.cvd_slope < 0.0,
            };
            if cvd_confirms {
                trigger_score = trigger_score.saturating_add(5);
                why.push("CVD confirms breakout direction".into());
            }

            let score = ScoreBreakdown::new(context_score, location_score, trigger_score, 8);

            return Some(Signal {
                id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                signal_type: SignalType::BreakoutAcceptance,
                direction,
                anchor_price: level_price,
                anchor_ts: last.start_ts,
                score,
                why,
                created_ts: ctx.now_ts,
                expired: false,
            });
        }

        None
    }
}
