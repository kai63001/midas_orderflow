#![allow(dead_code)]

use serde::{Deserialize, Serialize};

/// Score breakdown: context(0-30) + location(0-25) + trigger(0-35) + quality(0-10) = 0-100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    /// Regime alignment, higher-TF context (0-30).
    pub context: u8,
    /// Price at key level / VA edge / liquidity band (0-25).
    pub location: u8,
    /// Orderflow trigger quality: absorption, delta shift, sweep (0-35).
    pub trigger: u8,
    /// Data quality, spread, volatility conditions (0-10).
    pub quality: u8,
}

impl ScoreBreakdown {
    pub fn new(context: u8, location: u8, trigger: u8, quality: u8) -> Self {
        Self {
            context: context.min(30),
            location: location.min(25),
            trigger: trigger.min(35),
            quality: quality.min(10),
        }
    }

    pub fn total(&self) -> u8 {
        self.context
            .saturating_add(self.location)
            .saturating_add(self.trigger)
            .saturating_add(self.quality)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_clamping() {
        let s = ScoreBreakdown::new(50, 50, 50, 50);
        assert_eq!(s.context, 30);
        assert_eq!(s.location, 25);
        assert_eq!(s.trigger, 35);
        assert_eq!(s.quality, 10);
        assert_eq!(s.total(), 100);
    }

    #[test]
    fn score_total() {
        let s = ScoreBreakdown::new(20, 15, 25, 8);
        assert_eq!(s.total(), 68);
    }
}
