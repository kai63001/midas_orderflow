#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use crate::types::{BarType, InstrumentProfile};

/// Primary timeframe in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Timeframe {
    /// Duration in seconds (e.g., 300 = 5 min, 3600 = 1 hour).
    pub seconds: u32,
}

impl Timeframe {
    pub const M1: Self = Self { seconds: 60 };
    pub const M5: Self = Self { seconds: 300 };
    pub const M15: Self = Self { seconds: 900 };
    pub const H1: Self = Self { seconds: 3600 };

    /// All display timeframes in ascending order.
    pub const ALL_DISPLAY: [Self; 4] = [Self::M1, Self::M5, Self::M15, Self::H1];
}

impl std::fmt::Display for Timeframe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.seconds {
            60 => write!(f, "1m"),
            300 => write!(f, "5m"),
            900 => write!(f, "15m"),
            3600 => write!(f, "1H"),
            s => write!(f, "{}s", s),
        }
    }
}

/// Signal scoring thresholds by regime.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalThresholds {
    /// Minimum score for mean reversion signals.
    pub mean_reversion: u8,
    /// Minimum score for trend ride signals.
    pub trend_ride: u8,
    /// Minimum score for chaos regime signals.
    pub chaos: u8,
}

impl Default for SignalThresholds {
    fn default() -> Self {
        Self {
            mean_reversion: 78,
            trend_ride: 75,
            chaos: 85,
        }
    }
}

/// Guardrail configuration for signals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuardrailConfig {
    /// Cooldown per symbol in seconds.
    pub cooldown_secs: u32,
    /// One-shot per level cooldown in seconds.
    pub one_shot_secs: u32,
    /// Pause duration after data quality issue in seconds.
    pub data_quality_pause_secs: u32,
}

impl Default for GuardrailConfig {
    fn default() -> Self {
        Self {
            cooldown_secs: 600,           // 10 minutes
            one_shot_secs: 2700,          // 45 minutes
            data_quality_pause_secs: 120, // 2 minutes
        }
    }
}

/// Top-level application configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    /// Instrument profile for the active symbol.
    pub instrument: InstrumentProfile,
    /// Primary bar type.
    pub bar_type: BarType,
    /// Primary timeframe for trading signals.
    pub primary_tf: Timeframe,
    /// Context timeframe (higher TF for regime detection).
    pub context_tf: Timeframe,
    /// Footprint cluster size in ticks.
    pub footprint_cluster_ticks: u32,
    /// Number of recent trades to keep in the tape.
    pub tape_size: usize,
    /// Signal scoring thresholds.
    pub signal_thresholds: SignalThresholds,
    /// Signal guardrail configuration.
    pub guardrails: GuardrailConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            instrument: InstrumentProfile::default(),
            bar_type: BarType::Time,
            primary_tf: Timeframe::M5,
            context_tf: Timeframe::H1,
            footprint_cluster_ticks: 10, // 10 ticks per cluster ($1 for BTCUSDT at 0.10 tick)
            tape_size: 1000,
            signal_thresholds: SignalThresholds::default(),
            guardrails: GuardrailConfig::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.instrument.symbol, "BTCUSDT");
        assert_eq!(cfg.bar_type, BarType::Time);
        assert_eq!(cfg.primary_tf, Timeframe::M5);
        assert_eq!(cfg.context_tf, Timeframe::H1);
    }

    #[test]
    fn timeframe_display() {
        assert_eq!(format!("{}", Timeframe::M1), "1m");
        assert_eq!(format!("{}", Timeframe::M5), "5m");
        assert_eq!(format!("{}", Timeframe::M15), "15m");
        assert_eq!(format!("{}", Timeframe::H1), "1H");
        assert_eq!(format!("{}", Timeframe { seconds: 120 }), "120s");
    }

    #[test]
    fn signal_thresholds_defaults() {
        let t = SignalThresholds::default();
        assert_eq!(t.mean_reversion, 78);
        assert_eq!(t.trend_ride, 75);
        assert_eq!(t.chaos, 85);
    }

    #[test]
    fn serde_roundtrip() {
        let cfg = AppConfig::default();
        let json = serde_json::to_string(&cfg).unwrap();
        let back: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg, back);
    }
}
