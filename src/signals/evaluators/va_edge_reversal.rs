#![allow(dead_code)]

use crate::signals::regime::Regime;
use crate::signals::scoring::ScoreBreakdown;
use crate::signals::signal_types::{Signal, SignalDirection, SignalType};

use super::{SignalContext, SignalEvaluator};

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(10000);

/// Value Area Edge Reversal: price reaches VA boundary in balanced regime and reverses.
pub struct VaEdgeReversalEvaluator;

impl SignalEvaluator for VaEdgeReversalEvaluator {
    fn name(&self) -> &'static str {
        "Value Area Edge Reversal"
    }

    fn evaluate(&self, ctx: &SignalContext<'_>) -> Option<Signal> {
        // Best in balanced regime
        if ctx.regime != Regime::Balanced {
            return None;
        }

        let bars = ctx.bars_5m;
        if bars.len() < 3 {
            return None;
        }

        let last = &bars[bars.len() - 1];

        // Find nearest strong level (simulating VA edge)
        let nearest_level = ctx
            .liquidity_levels
            .iter()
            .filter(|(_, strength)| *strength > 60.0)
            .min_by(|(a, _), (b, _)| {
                let da = (a - last.ohlc.close).abs();
                let db = (b - last.ohlc.close).abs();
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            });

        let (level_price, level_strength) = nearest_level?;

        // Must be close to the level
        if (level_price - last.ohlc.close).abs() > ctx.tick_size * 10.0 {
            return None;
        }

        // Determine direction based on whether we're at upper or lower edge
        let direction = if last.ohlc.close > ctx.vwap {
            // At upper edge, expect reversal down
            SignalDirection::Short
        } else {
            // At lower edge, expect reversal up
            SignalDirection::Long
        };

        // Need reversal candle
        let is_reversal = match direction {
            SignalDirection::Long => {
                last.ohlc.is_bullish() && last.ohlc.body() > last.ohlc.range() * 0.4
            }
            SignalDirection::Short => {
                !last.ohlc.is_bullish() && last.ohlc.body() > last.ohlc.range() * 0.4
            }
        };

        if !is_reversal {
            return None;
        }

        let mut why = Vec::new();

        // Context
        why.push(format!("Regime: {} (mean reversion)", ctx.regime));
        let context_score: u8 = 25;

        // Location
        why.push(format!(
            "At key level {:.2} (strength: {:.0})",
            level_price, level_strength
        ));
        let location_score = (level_strength * 0.25).min(25.0) as u8;

        // Trigger
        why.push(format!(
            "Reversal candle at {} edge",
            if direction == SignalDirection::Long {
                "lower"
            } else {
                "upper"
            }
        ));
        let mut trigger_score: u8 = 22;

        // CVD divergence strengthens signal
        let cvd_diverges = match direction {
            SignalDirection::Long => ctx.cvd_slope > 0.0, // buying into the dip
            SignalDirection::Short => ctx.cvd_slope < 0.0,
        };
        if cvd_diverges {
            trigger_score = trigger_score.saturating_add(8);
            why.push("CVD divergence at edge".into());
        }

        let score = ScoreBreakdown::new(context_score, location_score, trigger_score, 8);

        Some(Signal {
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            signal_type: SignalType::ValueAreaEdgeReversal,
            direction,
            anchor_price: *level_price,
            anchor_ts: last.start_ts,
            score,
            why,
            created_ts: ctx.now_ts,
            expired: false,
        })
    }
}
