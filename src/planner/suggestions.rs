#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use crate::signals::signal_types::{Signal, SignalDirection};

/// Suggested trade plan with entry, SL, and TP levels.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradePlan {
    pub direction: SignalDirection,
    pub entry_zone: EntryZone,
    pub stop_loss: StopLevel,
    pub take_profit_1: f64,
    pub take_profit_2: Option<f64>,
    pub trailing_mode: TrailingMode,
    pub risk_reward: f64,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryZone {
    pub ideal: f64,
    pub worst: f64,
    pub strategy: EntryStrategy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryStrategy {
    /// Join at the level (passive).
    JoinAtLevel,
    /// Front-run the level slightly.
    FrontRun,
}

impl std::fmt::Display for EntryStrategy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::JoinAtLevel => write!(f, "Join at Level"),
            Self::FrontRun => write!(f, "Front-Run"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StopLevel {
    pub price: f64,
    pub buffer_ticks: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrailingMode {
    /// No trailing, fixed TP.
    Fixed,
    /// Trail behind swing structure.
    SwingStructure,
    /// Trail behind VWAP.
    Vwap,
}

impl std::fmt::Display for TrailingMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Fixed => write!(f, "Fixed TP"),
            Self::SwingStructure => write!(f, "Swing Trail"),
            Self::Vwap => write!(f, "VWAP Trail"),
        }
    }
}

/// Generate a trade plan from a signal and market context.
pub fn generate_plan(
    signal: &Signal,
    liquidity_levels: &[(f64, f64)], // (price, strength)
    atr_5m: f64,
    tick_size: f64,
    vwap: f64,
) -> TradePlan {
    let is_long = signal.direction == SignalDirection::Long;

    // Entry zone: join at anchor or front-run slightly
    let entry_ideal = signal.anchor_price;
    let front_run_offset = tick_size * 2.0;
    let entry_worst = if is_long {
        entry_ideal + front_run_offset
    } else {
        entry_ideal - front_run_offset
    };

    // SL: behind defended zone + volatility buffer
    // buffer_ticks = max(2, round(0.15 * ATR(5m) / tick_size))
    let buffer_ticks = (0.15 * atr_5m / tick_size).round().max(2.0) as i64;
    let buffer = buffer_ticks as f64 * tick_size;

    // Find nearest defended level behind entry for SL placement
    let sl_price = if is_long {
        // Look for support below entry
        let support = liquidity_levels
            .iter()
            .filter(|(p, s)| *p < entry_ideal && *s > 40.0)
            .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        match support {
            Some((p, _)) => p - buffer,
            None => entry_ideal - atr_5m - buffer,
        }
    } else {
        // Look for resistance above entry
        let resistance = liquidity_levels
            .iter()
            .filter(|(p, s)| *p > entry_ideal && *s > 40.0)
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        match resistance {
            Some((p, _)) => p + buffer,
            None => entry_ideal + atr_5m + buffer,
        }
    };

    // TP: next strong level in trade direction
    let mut targets: Vec<f64> = if is_long {
        liquidity_levels
            .iter()
            .filter(|(p, s)| *p > entry_ideal && *s > 30.0)
            .map(|(p, _)| *p)
            .collect()
    } else {
        liquidity_levels
            .iter()
            .filter(|(p, s)| *p < entry_ideal && *s > 30.0)
            .map(|(p, _)| *p)
            .collect()
    };

    if is_long {
        targets.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    } else {
        targets.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    }

    let tp1 = targets.first().copied().unwrap_or(if is_long {
        entry_ideal + atr_5m * 1.5
    } else {
        entry_ideal - atr_5m * 1.5
    });

    let tp2 = targets.get(1).copied();

    // Risk/reward
    let risk = (entry_ideal - sl_price).abs();
    let reward = (tp1 - entry_ideal).abs();
    let rr = if risk > 0.0 { reward / risk } else { 0.0 };

    // Trailing mode suggestion
    let trailing = if rr > 2.5 {
        TrailingMode::SwingStructure
    } else if (vwap - entry_ideal).abs() < atr_5m * 0.5 {
        TrailingMode::Vwap
    } else {
        TrailingMode::Fixed
    };

    let mut notes = Vec::new();
    notes.push(format!("R:R = {:.2}", rr));
    notes.push(format!("SL buffer: {} ticks", buffer_ticks));
    if rr < 1.0 {
        notes.push("Warning: R:R < 1.0, consider skipping".into());
    }

    TradePlan {
        direction: signal.direction,
        entry_zone: EntryZone {
            ideal: entry_ideal,
            worst: entry_worst,
            strategy: EntryStrategy::JoinAtLevel,
        },
        stop_loss: StopLevel {
            price: sl_price,
            buffer_ticks,
            reason: "Behind defended zone + ATR buffer".into(),
        },
        take_profit_1: tp1,
        take_profit_2: tp2,
        trailing_mode: trailing,
        risk_reward: rr,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signals::scoring::ScoreBreakdown;
    use crate::signals::signal_types::SignalType;

    fn make_signal(direction: SignalDirection, price: f64) -> Signal {
        Signal {
            id: 1,
            signal_type: SignalType::TrendPullbackContinuation,
            direction,
            anchor_price: price,
            anchor_ts: 1_700_000_000_000,
            score: ScoreBreakdown::new(25, 20, 28, 8),
            why: vec!["test".into()],
            created_ts: 1_700_000_000_000,
            expired: false,
        }
    }

    #[test]
    fn long_plan_generation() {
        let signal = make_signal(SignalDirection::Long, 42_500.0);
        let levels = vec![
            (42_400.0, 70.0), // support below
            (42_600.0, 60.0), // resistance above (TP1)
            (42_800.0, 50.0), // TP2
        ];
        let plan = generate_plan(&signal, &levels, 50.0, 0.10, 42_480.0);

        assert_eq!(plan.direction, SignalDirection::Long);
        assert!(plan.stop_loss.price < 42_400.0); // below support + buffer
        assert!((plan.take_profit_1 - 42_600.0).abs() < f64::EPSILON);
        assert!(plan.risk_reward > 0.0);
    }

    #[test]
    fn short_plan_generation() {
        let signal = make_signal(SignalDirection::Short, 42_600.0);
        let levels = vec![
            (42_400.0, 60.0), // TP1
            (42_700.0, 70.0), // resistance above (SL zone)
        ];
        let plan = generate_plan(&signal, &levels, 50.0, 0.10, 42_550.0);

        assert_eq!(plan.direction, SignalDirection::Short);
        assert!(plan.stop_loss.price > 42_700.0);
        assert!((plan.take_profit_1 - 42_400.0).abs() < f64::EPSILON);
    }
}
