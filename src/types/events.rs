#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use super::ohlc::Ohlc;
use super::side::Side;

/// A single trade execution.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Trade {
    /// Timestamp in milliseconds since epoch.
    pub ts: i64,
    /// Trade price.
    pub price: f64,
    /// Trade quantity.
    pub qty: f64,
    /// Aggressor side.
    pub side: Side,
}

/// A full L2 order book snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookSnapshot {
    /// Timestamp in milliseconds since epoch.
    pub ts: i64,
    /// Bid levels: (price, quantity), sorted descending by price.
    pub bids: Vec<(f64, f64)>,
    /// Ask levels: (price, quantity), sorted ascending by price.
    pub asks: Vec<(f64, f64)>,
}

/// An incremental L2 order book update.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BookDelta {
    /// Timestamp in milliseconds since epoch.
    pub ts: i64,
    /// Which side of the book changed.
    pub side: Side,
    /// Price level that changed.
    pub price: f64,
    /// New quantity at this level (0.0 means level removed).
    pub qty: f64,
}

/// Bar type for aggregation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BarType {
    Time,
    Tick,
    Range,
}

impl std::fmt::Display for BarType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BarType::Time => write!(f, "TIME"),
            BarType::Tick => write!(f, "TICK"),
            BarType::Range => write!(f, "RANGE"),
        }
    }
}

/// A completed price bar with volume/delta/VWAP data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    /// Bar start timestamp (ms).
    pub start_ts: i64,
    /// Bar end timestamp (ms).
    pub end_ts: i64,
    /// OHLC prices.
    pub ohlc: Ohlc,
    /// Total volume in this bar.
    pub volume: f64,
    /// Delta (buy volume - sell volume).
    pub delta: f64,
    /// Volume-weighted average price.
    pub vwap: f64,
    /// Number of trades in this bar.
    pub trade_count: u64,
    /// Bar aggregation type.
    pub bar_type: BarType,
}

/// Severity of a data quality issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataQualitySeverity {
    /// Informational (e.g., reconnected successfully).
    Info,
    /// Data may have gaps but is usable.
    Warning,
    /// Significant data loss; signals should be paused.
    Error,
}

/// Event emitted when data quality changes (gaps, resync, reconnects).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DataQualityEvent {
    /// Timestamp in milliseconds since epoch.
    pub ts: i64,
    /// Severity of the issue.
    pub severity: DataQualitySeverity,
    /// Human-readable description.
    pub message: String,
}

/// Unified market data event — all computations consume these types only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MarketEvent {
    Trade(Trade),
    BookSnapshot(BookSnapshot),
    BookDelta(BookDelta),
    DataQuality(DataQualityEvent),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trade_construction() {
        let trade = Trade {
            ts: 1_700_000_000_000,
            price: 42_500.50,
            qty: 0.5,
            side: Side::Bid,
        };
        assert_eq!(trade.ts, 1_700_000_000_000);
        assert!((trade.price - 42_500.50).abs() < f64::EPSILON);
        assert!((trade.qty - 0.5).abs() < f64::EPSILON);
        assert_eq!(trade.side, Side::Bid);
    }

    #[test]
    fn book_snapshot_construction() {
        let snap = BookSnapshot {
            ts: 1_700_000_000_000,
            bids: vec![(42_500.0, 1.0), (42_499.0, 2.5)],
            asks: vec![(42_501.0, 0.8), (42_502.0, 3.0)],
        };
        assert_eq!(snap.bids.len(), 2);
        assert_eq!(snap.asks.len(), 2);
    }

    #[test]
    fn book_delta_remove_level() {
        let delta = BookDelta {
            ts: 1_700_000_000_000,
            side: Side::Ask,
            price: 42_501.0,
            qty: 0.0, // level removed
        };
        assert!((delta.qty).abs() < f64::EPSILON);
    }

    #[test]
    fn bar_construction() {
        let bar = Bar {
            start_ts: 1_700_000_000_000,
            end_ts: 1_700_000_300_000,
            ohlc: Ohlc::new(42_500.0, 42_600.0, 42_450.0, 42_550.0),
            volume: 150.0,
            delta: 25.0,
            vwap: 42_530.0,
            trade_count: 420,
            bar_type: BarType::Time,
        };
        assert!(bar.ohlc.is_bullish());
        assert_eq!(bar.trade_count, 420);
    }

    #[test]
    fn data_quality_event() {
        let evt = DataQualityEvent {
            ts: 1_700_000_000_000,
            severity: DataQualitySeverity::Warning,
            message: "Sequence gap detected, requesting snapshot".into(),
        };
        assert_eq!(evt.severity, DataQualitySeverity::Warning);
    }

    #[test]
    fn market_event_variants() {
        let trade_evt = MarketEvent::Trade(Trade {
            ts: 1_700_000_000_000,
            price: 42_500.0,
            qty: 1.0,
            side: Side::Ask,
        });
        assert!(matches!(trade_evt, MarketEvent::Trade(_)));

        let quality_evt = MarketEvent::DataQuality(DataQualityEvent {
            ts: 1_700_000_000_000,
            severity: DataQualitySeverity::Info,
            message: "Reconnected".into(),
        });
        assert!(matches!(quality_evt, MarketEvent::DataQuality(_)));
    }

    #[test]
    fn serde_roundtrip_market_event() {
        let evt = MarketEvent::Trade(Trade {
            ts: 1_700_000_000_000,
            price: 42_500.50,
            qty: 0.123,
            side: Side::Bid,
        });
        let json = serde_json::to_string(&evt).unwrap();
        let back: MarketEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(evt, back);
    }

    #[test]
    fn serde_roundtrip_book_snapshot() {
        let snap = MarketEvent::BookSnapshot(BookSnapshot {
            ts: 1_700_000_000_000,
            bids: vec![(42_500.0, 1.0)],
            asks: vec![(42_501.0, 0.8)],
        });
        let json = serde_json::to_string(&snap).unwrap();
        let back: MarketEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(snap, back);
    }

    #[test]
    fn bar_type_display() {
        assert_eq!(format!("{}", BarType::Time), "TIME");
        assert_eq!(format!("{}", BarType::Tick), "TICK");
        assert_eq!(format!("{}", BarType::Range), "RANGE");
    }
}
