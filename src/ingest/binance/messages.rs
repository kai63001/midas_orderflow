#![allow(dead_code)]

//! Binance Futures WebSocket and REST message types.
//!
//! All price/quantity fields arrive as JSON strings from Binance;
//! we deserialize them as `String` and parse in the adapter layer.

use serde::Deserialize;

/// An aggregate trade from the `{symbol}@aggTrade` stream (Binance Futures).
///
/// Binance USDT-M Futures only provides `@aggTrade` (not `@trade`).
/// Aggregate trades bundle fills with the same price and taker side
/// every 100ms.
///
/// Example payload:
/// ```json
/// {
///   "e": "aggTrade",
///   "E": 1672515782136,
///   "s": "BTCUSDT",
///   "a": 5933014,
///   "p": "42500.10",
///   "q": "0.500",
///   "f": 100,
///   "l": 105,
///   "T": 1672515782136,
///   "m": true
/// }
/// ```
#[derive(Debug, Clone, Deserialize)]
pub struct BinanceTrade {
    /// Event type (always "aggTrade").
    #[serde(rename = "e")]
    pub event_type: String,

    /// Event time (ms).
    #[serde(rename = "E")]
    pub event_time: i64,

    /// Symbol.
    #[serde(rename = "s")]
    pub symbol: String,

    /// Aggregate trade ID.
    #[serde(rename = "a")]
    pub agg_trade_id: u64,

    /// Price (string).
    #[serde(rename = "p")]
    pub price: String,

    /// Quantity (string — includes RPI order trades).
    #[serde(rename = "q")]
    pub qty: String,

    /// First trade ID in this aggregation.
    #[serde(rename = "f")]
    pub first_trade_id: u64,

    /// Last trade ID in this aggregation.
    #[serde(rename = "l")]
    pub last_trade_id: u64,

    /// Trade time (ms).
    #[serde(rename = "T")]
    pub trade_time: i64,

    /// Is the buyer the market maker?
    /// `true` means the sell side was the aggressor (taker sold).
    /// `false` means the buy side was the aggressor (taker bought).
    #[serde(rename = "m")]
    pub is_buyer_maker: bool,
}

/// An incremental depth update from the `{symbol}@depth@100ms` stream.
///
/// Example payload:
/// ```json
/// {
///   "e": "depthUpdate",
///   "E": 1672515782136,
///   "s": "BTCUSDT",
///   "U": 157,
///   "u": 160,
///   "pu": 156,
///   "b": [["42500.10","1.000"], ["42499.00","0.500"]],
///   "a": [["42501.00","2.000"]]
/// }
/// ```
#[derive(Debug, Clone, Deserialize)]
pub struct BinanceDepthUpdate {
    /// Event type (always "depthUpdate").
    #[serde(rename = "e")]
    pub event_type: String,

    /// Event time (ms).
    #[serde(rename = "E")]
    pub event_time: i64,

    /// Symbol.
    #[serde(rename = "s")]
    pub symbol: String,

    /// First update ID in this event.
    #[serde(rename = "U")]
    pub first_update_id: u64,

    /// Final update ID in this event.
    #[serde(rename = "u")]
    pub final_update_id: u64,

    /// Previous final update ID (Binance futures only).
    #[serde(rename = "pu")]
    pub prev_final_update_id: u64,

    /// Bid updates: each entry is `["price", "qty"]`.
    #[serde(rename = "b")]
    pub bids: Vec<[String; 2]>,

    /// Ask updates: each entry is `["price", "qty"]`.
    #[serde(rename = "a")]
    pub asks: Vec<[String; 2]>,
}

/// Full depth snapshot from the REST endpoint.
///
/// GET `https://fapi.binance.com/fapi/v1/depth?symbol=BTCUSDT&limit=1000`
///
/// Example payload:
/// ```json
/// {
///   "lastUpdateId": 160,
///   "E": 1672515782136,
///   "T": 1672515782136,
///   "bids": [["42500.10","1.000"],["42499.00","0.500"]],
///   "asks": [["42501.00","2.000"]]
/// }
/// ```
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BinanceDepthSnapshot {
    /// The last update ID included in this snapshot.
    pub last_update_id: u64,

    /// Event time (ms) — present on futures depth.
    #[serde(rename = "E")]
    pub event_time: Option<i64>,

    /// Transaction time (ms) — present on futures depth.
    #[serde(rename = "T")]
    pub transaction_time: Option<i64>,

    /// Bid levels: each entry is `["price", "qty"]`.
    pub bids: Vec<[String; 2]>,

    /// Ask levels: each entry is `["price", "qty"]`.
    pub asks: Vec<[String; 2]>,
}

/// Wrapper enum to distinguish between combined-stream message types.
/// Binance combined streams send `{"stream":"...","data":{...}}` when using
/// the combined endpoint, but when using the raw ws endpoint with a path like
/// `/ws/btcusdt@trade/btcusdt@depth@100ms`, messages arrive unwrapped.
/// We detect the type from the `"e"` field.
#[derive(Debug, Clone)]
pub enum BinanceWsMessage {
    Trade(BinanceTrade),
    DepthUpdate(BinanceDepthUpdate),
}

/// Minimal peek structure to determine the event type from raw JSON.
#[derive(Debug, Deserialize)]
struct EventTypePeek {
    #[serde(rename = "e")]
    event_type: String,
}

impl BinanceWsMessage {
    /// Parse a raw JSON text message into a typed `BinanceWsMessage`.
    ///
    /// Returns `None` for event types we don't handle (e.g., bookTicker).
    pub fn from_json(text: &str) -> anyhow::Result<Option<Self>> {
        let peek: EventTypePeek = serde_json::from_str(text)?;
        match peek.event_type.as_str() {
            "aggTrade" => {
                let trade: BinanceTrade = serde_json::from_str(text)?;
                Ok(Some(BinanceWsMessage::Trade(trade)))
            }
            "depthUpdate" => {
                let depth: BinanceDepthUpdate = serde_json::from_str(text)?;
                Ok(Some(BinanceWsMessage::DepthUpdate(depth)))
            }
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_trade_message() {
        let json = r#"{
            "e": "aggTrade",
            "E": 1672515782136,
            "s": "BTCUSDT",
            "a": 5933014,
            "p": "42500.10",
            "q": "0.500",
            "f": 100,
            "l": 105,
            "T": 1672515782136,
            "m": true
        }"#;
        let msg = BinanceWsMessage::from_json(json).unwrap().unwrap();
        match msg {
            BinanceWsMessage::Trade(t) => {
                assert_eq!(t.event_type, "aggTrade");
                assert_eq!(t.event_time, 1672515782136);
                assert_eq!(t.symbol, "BTCUSDT");
                assert_eq!(t.agg_trade_id, 5933014);
                assert_eq!(t.price, "42500.10");
                assert_eq!(t.qty, "0.500");
                assert_eq!(t.first_trade_id, 100);
                assert_eq!(t.last_trade_id, 105);
                assert!(t.is_buyer_maker);
            }
            _ => panic!("Expected Trade variant"),
        }
    }

    #[test]
    fn parse_depth_update_message() {
        let json = r#"{
            "e": "depthUpdate",
            "E": 1672515782136,
            "s": "BTCUSDT",
            "U": 157,
            "u": 160,
            "pu": 156,
            "b": [["42500.10","1.000"],["42499.00","0.500"]],
            "a": [["42501.00","2.000"]]
        }"#;
        let msg = BinanceWsMessage::from_json(json).unwrap().unwrap();
        match msg {
            BinanceWsMessage::DepthUpdate(d) => {
                assert_eq!(d.first_update_id, 157);
                assert_eq!(d.final_update_id, 160);
                assert_eq!(d.prev_final_update_id, 156);
                assert_eq!(d.bids.len(), 2);
                assert_eq!(d.asks.len(), 1);
                assert_eq!(d.bids[0][0], "42500.10");
                assert_eq!(d.bids[0][1], "1.000");
            }
            _ => panic!("Expected DepthUpdate variant"),
        }
    }

    #[test]
    fn parse_depth_snapshot_rest() {
        let json = r#"{
            "lastUpdateId": 160,
            "E": 1672515782136,
            "T": 1672515782136,
            "bids": [["42500.10","1.000"],["42499.00","0.500"]],
            "asks": [["42501.00","2.000"],["42502.00","3.000"]]
        }"#;
        let snap: BinanceDepthSnapshot = serde_json::from_str(json).unwrap();
        assert_eq!(snap.last_update_id, 160);
        assert_eq!(snap.bids.len(), 2);
        assert_eq!(snap.asks.len(), 2);
        assert_eq!(snap.event_time, Some(1672515782136));
    }

    #[test]
    fn parse_unknown_event_type_returns_none() {
        let json = r#"{"e": "bookTicker", "u": 123, "s": "BTCUSDT", "b": "42500", "B": "1", "a": "42501", "A": "1"}"#;
        let result = BinanceWsMessage::from_json(json).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn parse_invalid_json_returns_error() {
        let result = BinanceWsMessage::from_json("not json at all");
        assert!(result.is_err());
    }

    #[test]
    fn depth_snapshot_without_optional_fields() {
        // Spot endpoint may not include E and T fields
        let json = r#"{
            "lastUpdateId": 42,
            "bids": [["100.0","5.0"]],
            "asks": [["101.0","3.0"]]
        }"#;
        let snap: BinanceDepthSnapshot = serde_json::from_str(json).unwrap();
        assert_eq!(snap.last_update_id, 42);
        assert!(snap.event_time.is_none());
        assert!(snap.transaction_time.is_none());
    }
}
