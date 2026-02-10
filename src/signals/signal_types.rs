#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use super::scoring::ScoreBreakdown;

/// Unique signal identifier.
pub type SignalId = u64;

/// Signal type classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SignalType {
    TrendPullbackContinuation,
    ValueAreaEdgeReversal,
    LiquiditySweepReclaim,
    BreakoutAcceptance,
}

impl std::fmt::Display for SignalType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TrendPullbackContinuation => write!(f, "Trend Pullback"),
            Self::ValueAreaEdgeReversal => write!(f, "VA Edge Reversal"),
            Self::LiquiditySweepReclaim => write!(f, "Sweep→Reclaim"),
            Self::BreakoutAcceptance => write!(f, "Breakout Accept"),
        }
    }
}

/// Direction the signal suggests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignalDirection {
    Long,
    Short,
}

/// A generated trading signal with explainable scoring.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Signal {
    pub id: SignalId,
    pub signal_type: SignalType,
    pub direction: SignalDirection,
    pub anchor_price: f64,
    pub anchor_ts: i64,
    pub score: ScoreBreakdown,
    pub why: Vec<String>,
    pub created_ts: i64,
    pub expired: bool,
}

impl Signal {
    pub fn total_score(&self) -> u8 {
        self.score.total()
    }
}
