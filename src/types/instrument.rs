#![allow(dead_code)]

use serde::{Deserialize, Serialize};

/// Instrument profile defining trading parameters for a symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstrumentProfile {
    /// Trading symbol (e.g., "BTCUSDT").
    pub symbol: String,
    /// Minimum price increment.
    pub tick_size: f64,
    /// Minimum quantity increment.
    pub lot_size: f64,
    /// Number of decimal places for prices.
    pub price_precision: u8,
    /// Number of decimal places for quantities.
    pub qty_precision: u8,
    /// Default imbalance ratio threshold for footprint highlighting.
    pub imbalance_ratio: f64,
    /// Minimum volume threshold for significance.
    pub min_significant_volume: f64,
    /// Persistence window in milliseconds for liquidity scoring.
    pub persistence_window_ms: i64,
}

impl InstrumentProfile {
    /// Round a price to the nearest tick.
    pub fn round_to_tick(&self, price: f64) -> f64 {
        (price / self.tick_size).round() * self.tick_size
    }

    /// Convert a price to a discrete tick index (for use as map keys).
    pub fn price_to_tick_index(&self, price: f64) -> i64 {
        (price / self.tick_size).round() as i64
    }

    /// Convert a tick index back to a price.
    pub fn tick_index_to_price(&self, index: i64) -> f64 {
        index as f64 * self.tick_size
    }
}

impl Default for InstrumentProfile {
    /// Default profile for Binance BTCUSDT perpetual.
    fn default() -> Self {
        Self {
            symbol: "BTCUSDT".into(),
            tick_size: 0.10,
            lot_size: 0.001,
            price_precision: 2,
            qty_precision: 3,
            imbalance_ratio: 3.0,
            min_significant_volume: 1.0,
            persistence_window_ms: 60_000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile() {
        let p = InstrumentProfile::default();
        assert_eq!(p.symbol, "BTCUSDT");
        assert!((p.tick_size - 0.10).abs() < f64::EPSILON);
        assert!((p.lot_size - 0.001).abs() < f64::EPSILON);
    }

    #[test]
    fn round_to_tick() {
        let p = InstrumentProfile::default(); // tick_size = 0.10
        let rounded = p.round_to_tick(42_500.123);
        assert!((rounded - 42_500.10).abs() < 1e-9);

        let rounded2 = p.round_to_tick(42_500.05);
        assert!((rounded2 - 42_500.10).abs() < 1e-9);
    }

    #[test]
    fn tick_index_roundtrip() {
        let p = InstrumentProfile::default();
        let price = 42_500.30;
        let idx = p.price_to_tick_index(price);
        let back = p.tick_index_to_price(idx);
        assert!((back - 42_500.30).abs() < 1e-9);
    }

    #[test]
    fn serde_roundtrip() {
        let p = InstrumentProfile::default();
        let json = serde_json::to_string(&p).unwrap();
        let back: InstrumentProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }
}
