#![allow(dead_code, unused_assignments)]

use crate::signals::regime::Regime;
use crate::signals::scoring::ScoreBreakdown;
use crate::signals::signal_types::{Signal, SignalDirection, SignalType};

use super::{SignalContext, SignalEvaluator};

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Trend Pullback Continuation: price pulls back to a key level within a trending regime.
pub struct TrendPullbackEvaluator;

impl SignalEvaluator for TrendPullbackEvaluator {
    fn name(&self) -> &'static str {
        "Trend Pullback Continuation"
    }

    fn evaluate(&self, ctx: &SignalContext<'_>) -> Option<Signal> {
        // Must be in a trend regime
        let direction = match ctx.regime {
            Regime::TrendUp => SignalDirection::Long,
            Regime::TrendDown => SignalDirection::Short,
            _ => return None,
        };

        let bars = ctx.bars_5m;
        if bars.len() < 5 {
            return None;
        }

        let last = &bars[bars.len() - 1];
        let prev = &bars[bars.len() - 2];

        // Detect pullback: in uptrend, current bar's low dips below previous bar's low
        // In downtrend, current bar's high exceeds previous bar's high
        let is_pullback = match direction {
            SignalDirection::Long => last.ohlc.low < prev.ohlc.low && last.ohlc.is_bullish(),
            SignalDirection::Short => last.ohlc.high > prev.ohlc.high && !last.ohlc.is_bullish(),
        };

        if !is_pullback {
            return None;
        }

        // Check if pullback reached a liquidity level
        let anchor_price = match direction {
            SignalDirection::Long => last.ohlc.low,
            SignalDirection::Short => last.ohlc.high,
        };

        let near_level = ctx
            .liquidity_levels
            .iter()
            .find(|(price, _strength)| (price - anchor_price).abs() < ctx.tick_size * 5.0);

        let mut why = Vec::new();
        let mut context_score: u8 = 0;
        let mut location_score: u8 = 0;
        let mut trigger_score: u8 = 0;
        let quality_score: u8 = 8; // default decent quality

        // Context: regime alignment
        why.push(format!("Regime: {}", ctx.regime));
        context_score = 22;

        // CVD confirmation
        let cvd_confirms = match direction {
            SignalDirection::Long => ctx.cvd_slope > 0.0,
            SignalDirection::Short => ctx.cvd_slope < 0.0,
        };
        if cvd_confirms {
            context_score = context_score.saturating_add(6);
            why.push("CVD slope confirms trend direction".into());
        }

        // Location: near key level
        if let Some((_price, strength)) = near_level {
            location_score = (strength * 0.25) as u8;
            why.push(format!(
                "Pullback near key level (strength: {:.0})",
                strength
            ));
        } else {
            location_score = 8;
            why.push("Pullback in open space (no nearby level)".into());
        }

        // Trigger: bullish/bearish close after pullback
        trigger_score = 20;
        why.push(format!(
            "{} close after pullback dip",
            if last.ohlc.is_bullish() {
                "Bullish"
            } else {
                "Bearish"
            }
        ));

        // VWAP alignment
        let vwap_ok = match direction {
            SignalDirection::Long => last.ohlc.close > ctx.vwap,
            SignalDirection::Short => last.ohlc.close < ctx.vwap,
        };
        if vwap_ok {
            trigger_score = trigger_score.saturating_add(8);
            why.push("Price respecting VWAP direction".into());
        }

        let score =
            ScoreBreakdown::new(context_score, location_score, trigger_score, quality_score);

        Some(Signal {
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            signal_type: SignalType::TrendPullbackContinuation,
            direction,
            anchor_price,
            anchor_ts: last.start_ts,
            score,
            why,
            created_ts: ctx.now_ts,
            expired: false,
        })
    }
}
