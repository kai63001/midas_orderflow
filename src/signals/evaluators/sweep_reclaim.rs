#![allow(dead_code)]

use crate::signals::scoring::ScoreBreakdown;
use crate::signals::signal_types::{Signal, SignalDirection, SignalType};

use super::{SignalContext, SignalEvaluator};

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(20000);

/// Liquidity Sweep → Reclaim: price sweeps past a key level then reclaims it.
pub struct SweepReclaimEvaluator;

impl SignalEvaluator for SweepReclaimEvaluator {
    fn name(&self) -> &'static str {
        "Liquidity Sweep → Reclaim"
    }

    fn evaluate(&self, ctx: &SignalContext<'_>) -> Option<Signal> {
        let bars = ctx.bars_5m;
        if bars.len() < 3 {
            return None;
        }

        let last = &bars[bars.len() - 1];
        let prev = &bars[bars.len() - 2];

        // Look for sweep-reclaim pattern at strong levels
        for &(level_price, strength) in ctx.liquidity_levels.iter() {
            if strength < 50.0 {
                continue;
            }

            // Long sweep-reclaim: prev bar swept below level, current bar closed back above
            let long_sweep = prev.ohlc.low < level_price
                && prev.ohlc.close < level_price
                && last.ohlc.close > level_price
                && last.ohlc.is_bullish();

            // Short sweep-reclaim: prev bar swept above level, current bar closed back below
            let short_sweep = prev.ohlc.high > level_price
                && prev.ohlc.close > level_price
                && last.ohlc.close < level_price
                && !last.ohlc.is_bullish();

            if !long_sweep && !short_sweep {
                continue;
            }

            let direction = if long_sweep {
                SignalDirection::Long
            } else {
                SignalDirection::Short
            };

            let mut why = Vec::new();

            // Context
            why.push(format!("Regime: {}", ctx.regime));
            let context_score: u8 = 20;

            // Location — at a strong level
            why.push(format!(
                "Sweep-reclaim at level {:.2} (strength: {:.0})",
                level_price, strength
            ));
            let location_score = (strength * 0.25).min(25.0) as u8;

            // Trigger
            why.push(format!(
                "Price swept {} level then reclaimed with {} close",
                if long_sweep { "below" } else { "above" },
                if last.ohlc.is_bullish() {
                    "bullish"
                } else {
                    "bearish"
                }
            ));
            let mut trigger_score: u8 = 25;

            // Strong reclaim candle body
            if last.ohlc.body() > last.ohlc.range() * 0.5 {
                trigger_score = trigger_score.saturating_add(5);
                why.push("Strong reclaim candle body".into());
            }

            // CVD confirmation
            let cvd_confirms = match direction {
                SignalDirection::Long => ctx.cvd_slope > 0.0,
                SignalDirection::Short => ctx.cvd_slope < 0.0,
            };
            if cvd_confirms {
                trigger_score = trigger_score.saturating_add(5);
                why.push("CVD confirms reclaim direction".into());
            }

            let score = ScoreBreakdown::new(context_score, location_score, trigger_score, 8);

            return Some(Signal {
                id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                signal_type: SignalType::LiquiditySweepReclaim,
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
