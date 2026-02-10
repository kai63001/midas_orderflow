#![allow(dead_code)]

use serde::{Deserialize, Serialize};

/// Open-High-Low-Close price data.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ohlc {
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
}

impl Ohlc {
    pub fn new(open: f64, high: f64, low: f64, close: f64) -> Self {
        Self {
            open,
            high,
            low,
            close,
        }
    }

    /// True if close >= open (bullish or neutral).
    pub fn is_bullish(&self) -> bool {
        self.close >= self.open
    }

    /// Body size (absolute difference between open and close).
    pub fn body(&self) -> f64 {
        (self.close - self.open).abs()
    }

    /// Full range from low to high.
    pub fn range(&self) -> f64 {
        self.high - self.low
    }

    /// Midpoint of the range.
    pub fn midpoint(&self) -> f64 {
        (self.high + self.low) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bullish_bearish() {
        let bull = Ohlc::new(100.0, 105.0, 99.0, 103.0);
        assert!(bull.is_bullish());

        let bear = Ohlc::new(103.0, 105.0, 99.0, 100.0);
        assert!(!bear.is_bullish());

        let doji = Ohlc::new(100.0, 102.0, 98.0, 100.0);
        assert!(doji.is_bullish()); // close == open → bullish
    }

    #[test]
    fn body_and_range() {
        let candle = Ohlc::new(100.0, 110.0, 95.0, 105.0);
        assert!((candle.body() - 5.0).abs() < f64::EPSILON);
        assert!((candle.range() - 15.0).abs() < f64::EPSILON);
        assert!((candle.midpoint() - 102.5).abs() < f64::EPSILON);
    }

    #[test]
    fn serde_roundtrip() {
        let ohlc = Ohlc::new(100.0, 110.0, 95.0, 105.0);
        let json = serde_json::to_string(&ohlc).unwrap();
        let back: Ohlc = serde_json::from_str(&json).unwrap();
        assert_eq!(ohlc, back);
    }
}
