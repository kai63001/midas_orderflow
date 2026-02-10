#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use crate::types::Bar;

/// Market regime detected from higher timeframe context (1H bars).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Regime {
    TrendUp,
    TrendDown,
    Balanced,
    HighVolChaos,
}

impl Regime {
    /// Which playbook this regime maps to.
    pub fn playbook(&self) -> Playbook {
        match self {
            Regime::TrendUp | Regime::TrendDown => Playbook::TrendRide,
            Regime::Balanced => Playbook::MeanReversion,
            Regime::HighVolChaos => Playbook::Chaos,
        }
    }
}

impl std::fmt::Display for Regime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Regime::TrendUp => write!(f, "TREND UP"),
            Regime::TrendDown => write!(f, "TREND DOWN"),
            Regime::Balanced => write!(f, "BALANCED"),
            Regime::HighVolChaos => write!(f, "HIGH VOL CHAOS"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Playbook {
    TrendRide,
    MeanReversion,
    Chaos,
}

/// Detect the current regime from 1H bars.
pub struct RegimeDetector {
    lookback: usize,
}

impl RegimeDetector {
    pub fn new(lookback: usize) -> Self {
        Self { lookback }
    }

    pub fn detect(&self, bars_1h: &[Bar]) -> Regime {
        if bars_1h.len() < 3 {
            return Regime::Balanced;
        }

        let recent = &bars_1h[bars_1h.len().saturating_sub(self.lookback)..];
        if recent.len() < 3 {
            return Regime::Balanced;
        }

        // Check volatility (average range vs recent range)
        let avg_range: f64 =
            recent.iter().map(|b| b.ohlc.range()).sum::<f64>() / recent.len() as f64;
        let last_range = recent.last().map(|b| b.ohlc.range()).unwrap_or(0.0);

        if last_range > avg_range * 2.5 {
            return Regime::HighVolChaos;
        }

        // Count higher-highs and lower-lows
        let mut hh = 0u32;
        let mut ll = 0u32;
        for w in recent.windows(2) {
            if w[1].ohlc.high > w[0].ohlc.high {
                hh += 1;
            }
            if w[1].ohlc.low < w[0].ohlc.low {
                ll += 1;
            }
        }

        let pair_count = (recent.len() - 1) as u32;
        let hh_ratio = hh as f64 / pair_count as f64;
        let ll_ratio = ll as f64 / pair_count as f64;

        if hh_ratio > 0.6 && ll_ratio < 0.3 {
            Regime::TrendUp
        } else if ll_ratio > 0.6 && hh_ratio < 0.3 {
            Regime::TrendDown
        } else {
            Regime::Balanced
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BarType, Ohlc};

    fn make_bar(open: f64, high: f64, low: f64, close: f64) -> Bar {
        Bar {
            start_ts: 0,
            end_ts: 0,
            ohlc: Ohlc::new(open, high, low, close),
            volume: 100.0,
            delta: 0.0,
            vwap: (high + low) / 2.0,
            trade_count: 10,
            bar_type: BarType::Time,
        }
    }

    #[test]
    fn trend_up_detection() {
        let bars = vec![
            make_bar(100.0, 105.0, 98.0, 104.0),
            make_bar(104.0, 110.0, 102.0, 109.0),
            make_bar(109.0, 115.0, 107.0, 114.0),
            make_bar(114.0, 120.0, 112.0, 119.0),
            make_bar(119.0, 125.0, 117.0, 124.0),
        ];
        let detector = RegimeDetector::new(5);
        assert_eq!(detector.detect(&bars), Regime::TrendUp);
    }

    #[test]
    fn trend_down_detection() {
        let bars = vec![
            make_bar(120.0, 122.0, 115.0, 116.0),
            make_bar(116.0, 118.0, 110.0, 111.0),
            make_bar(111.0, 113.0, 105.0, 106.0),
            make_bar(106.0, 108.0, 100.0, 101.0),
            make_bar(101.0, 103.0, 95.0, 96.0),
        ];
        let detector = RegimeDetector::new(5);
        assert_eq!(detector.detect(&bars), Regime::TrendDown);
    }

    #[test]
    fn balanced_detection() {
        let bars = vec![
            make_bar(100.0, 105.0, 95.0, 102.0),
            make_bar(102.0, 106.0, 98.0, 99.0),
            make_bar(99.0, 104.0, 96.0, 103.0),
            make_bar(103.0, 107.0, 99.0, 100.0),
            make_bar(100.0, 105.0, 97.0, 102.0),
        ];
        let detector = RegimeDetector::new(5);
        assert_eq!(detector.detect(&bars), Regime::Balanced);
    }

    #[test]
    fn insufficient_bars() {
        let detector = RegimeDetector::new(5);
        assert_eq!(detector.detect(&[]), Regime::Balanced);
        assert_eq!(
            detector.detect(&[make_bar(100.0, 105.0, 95.0, 102.0)]),
            Regime::Balanced
        );
    }
}
