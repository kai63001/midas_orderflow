#![allow(dead_code)]

//! Adapter: Binance-specific types --> unified vendor-agnostic types.
//!
//! This is the ONLY module that knows about Binance message fields.
//! All other modules consume `Trade`, `BookSnapshot`, `BookDelta`, etc.

use anyhow::{Context, Result};

use crate::types::{BookDelta, BookSnapshot, Side, Trade};

use super::messages::{BinanceDepthSnapshot, BinanceDepthUpdate, BinanceTrade};

/// Convert a `BinanceTrade` to a unified `Trade`.
///
/// Binance `m` (is_buyer_maker) field semantics:
/// - `m = true`  --> buyer is maker --> seller (ask) was the aggressor (taker sold into bid)
/// - `m = false` --> seller is maker --> buyer (bid) was the aggressor (taker bought from ask)
///
/// Our `Side` represents the aggressor side:
/// - `m = true`  --> aggressor = Ask (sell)
/// - `m = false` --> aggressor = Bid (buy)
pub fn binance_trade_to_trade(bt: &BinanceTrade) -> Result<Trade> {
    let price: f64 = bt
        .price
        .parse()
        .with_context(|| format!("Invalid trade price: '{}'", bt.price))?;
    let qty: f64 = bt
        .qty
        .parse()
        .with_context(|| format!("Invalid trade qty: '{}'", bt.qty))?;

    let side = if bt.is_buyer_maker {
        Side::Ask
    } else {
        Side::Bid
    };

    Ok(Trade {
        ts: bt.trade_time,
        price,
        qty,
        side,
    })
}

/// Parse a `["price", "qty"]` string pair into `(f64, f64)`.
fn parse_level(pair: &[String; 2]) -> Result<(f64, f64)> {
    let price: f64 = pair[0]
        .parse()
        .with_context(|| format!("Invalid level price: '{}'", pair[0]))?;
    let qty: f64 = pair[1]
        .parse()
        .with_context(|| format!("Invalid level qty: '{}'", pair[1]))?;
    Ok((price, qty))
}

/// Convert a `BinanceDepthSnapshot` (REST response) to a unified `BookSnapshot`.
///
/// The `ts` is taken from the event_time if present, otherwise caller-supplied.
pub fn binance_snapshot_to_book(
    snap: &BinanceDepthSnapshot,
    fallback_ts: i64,
) -> Result<BookSnapshot> {
    let ts = snap.event_time.unwrap_or(fallback_ts);

    let mut bids = Vec::with_capacity(snap.bids.len());
    for pair in &snap.bids {
        bids.push(parse_level(pair)?);
    }

    let mut asks = Vec::with_capacity(snap.asks.len());
    for pair in &snap.asks {
        asks.push(parse_level(pair)?);
    }

    Ok(BookSnapshot { ts, bids, asks })
}

/// Convert a `BinanceDepthUpdate` to a `Vec<BookDelta>`.
///
/// Each bid/ask entry becomes its own `BookDelta`.
/// Qty = 0.0 means the level was removed.
pub fn binance_depth_to_deltas(update: &BinanceDepthUpdate) -> Result<Vec<BookDelta>> {
    let ts = update.event_time;
    let mut deltas = Vec::with_capacity(update.bids.len() + update.asks.len());

    for pair in &update.bids {
        let (price, qty) = parse_level(pair)?;
        deltas.push(BookDelta {
            ts,
            side: Side::Bid,
            price,
            qty,
        });
    }

    for pair in &update.asks {
        let (price, qty) = parse_level(pair)?;
        deltas.push(BookDelta {
            ts,
            side: Side::Ask,
            price,
            qty,
        });
    }

    Ok(deltas)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_binance_trade(is_buyer_maker: bool) -> BinanceTrade {
        BinanceTrade {
            event_type: "aggTrade".into(),
            event_time: 1_700_000_000_000,
            symbol: "BTCUSDT".into(),
            agg_trade_id: 5933014,
            price: "42500.10".into(),
            qty: "0.500".into(),
            first_trade_id: 100,
            last_trade_id: 105,
            trade_time: 1_700_000_000_100,
            is_buyer_maker,
        }
    }

    #[test]
    fn trade_buyer_maker_true_means_ask_aggressor() {
        // m=true: buyer is maker, so seller (ask) was the taker/aggressor
        let bt = sample_binance_trade(true);
        let trade = binance_trade_to_trade(&bt).unwrap();
        assert_eq!(trade.side, Side::Ask);
        assert_eq!(trade.ts, 1_700_000_000_100);
        assert!((trade.price - 42500.10).abs() < 1e-9);
        assert!((trade.qty - 0.500).abs() < 1e-9);
    }

    #[test]
    fn trade_buyer_maker_false_means_bid_aggressor() {
        // m=false: seller is maker, so buyer (bid) was the taker/aggressor
        let bt = sample_binance_trade(false);
        let trade = binance_trade_to_trade(&bt).unwrap();
        assert_eq!(trade.side, Side::Bid);
    }

    #[test]
    fn trade_invalid_price_returns_error() {
        let mut bt = sample_binance_trade(true);
        bt.price = "not_a_number".into();
        assert!(binance_trade_to_trade(&bt).is_err());
    }

    #[test]
    fn trade_invalid_qty_returns_error() {
        let mut bt = sample_binance_trade(true);
        bt.qty = "".into();
        assert!(binance_trade_to_trade(&bt).is_err());
    }

    #[test]
    fn snapshot_conversion() {
        let snap = BinanceDepthSnapshot {
            last_update_id: 160,
            event_time: Some(1_700_000_000_000),
            transaction_time: Some(1_700_000_000_000),
            bids: vec![
                ["42500.00".into(), "1.000".into()],
                ["42499.50".into(), "2.500".into()],
            ],
            asks: vec![
                ["42500.50".into(), "0.800".into()],
                ["42501.00".into(), "3.000".into()],
            ],
        };

        let book = binance_snapshot_to_book(&snap, 0).unwrap();
        assert_eq!(book.ts, 1_700_000_000_000);
        assert_eq!(book.bids.len(), 2);
        assert_eq!(book.asks.len(), 2);
        assert!((book.bids[0].0 - 42500.00).abs() < 1e-9);
        assert!((book.bids[0].1 - 1.0).abs() < 1e-9);
        assert!((book.asks[1].0 - 42501.00).abs() < 1e-9);
        assert!((book.asks[1].1 - 3.0).abs() < 1e-9);
    }

    #[test]
    fn snapshot_uses_fallback_ts_when_event_time_missing() {
        let snap = BinanceDepthSnapshot {
            last_update_id: 42,
            event_time: None,
            transaction_time: None,
            bids: vec![["100.0".into(), "5.0".into()]],
            asks: vec![["101.0".into(), "3.0".into()]],
        };
        let fallback = 1_700_000_000_999;
        let book = binance_snapshot_to_book(&snap, fallback).unwrap();
        assert_eq!(book.ts, fallback);
    }

    #[test]
    fn snapshot_invalid_price_returns_error() {
        let snap = BinanceDepthSnapshot {
            last_update_id: 1,
            event_time: Some(0),
            transaction_time: None,
            bids: vec![["bad".into(), "1.0".into()]],
            asks: vec![],
        };
        assert!(binance_snapshot_to_book(&snap, 0).is_err());
    }

    #[test]
    fn depth_update_to_deltas() {
        let update = BinanceDepthUpdate {
            event_type: "depthUpdate".into(),
            event_time: 1_700_000_000_000,
            symbol: "BTCUSDT".into(),
            first_update_id: 157,
            final_update_id: 160,
            prev_final_update_id: 156,
            bids: vec![
                ["42500.00".into(), "1.500".into()],
                ["42499.00".into(), "0.000".into()], // level removed
            ],
            asks: vec![["42501.00".into(), "2.000".into()]],
        };

        let deltas = binance_depth_to_deltas(&update).unwrap();
        assert_eq!(deltas.len(), 3);

        // First bid delta
        assert_eq!(deltas[0].side, Side::Bid);
        assert!((deltas[0].price - 42500.00).abs() < 1e-9);
        assert!((deltas[0].qty - 1.500).abs() < 1e-9);

        // Second bid delta (removed level)
        assert_eq!(deltas[1].side, Side::Bid);
        assert!((deltas[1].qty).abs() < 1e-9);

        // Ask delta
        assert_eq!(deltas[2].side, Side::Ask);
        assert!((deltas[2].price - 42501.00).abs() < 1e-9);
        assert!((deltas[2].qty - 2.000).abs() < 1e-9);
    }

    #[test]
    fn depth_update_empty_sides() {
        let update = BinanceDepthUpdate {
            event_type: "depthUpdate".into(),
            event_time: 1_700_000_000_000,
            symbol: "BTCUSDT".into(),
            first_update_id: 1,
            final_update_id: 1,
            prev_final_update_id: 0,
            bids: vec![],
            asks: vec![],
        };

        let deltas = binance_depth_to_deltas(&update).unwrap();
        assert!(deltas.is_empty());
    }

    #[test]
    fn depth_update_invalid_qty_returns_error() {
        let update = BinanceDepthUpdate {
            event_type: "depthUpdate".into(),
            event_time: 0,
            symbol: "BTCUSDT".into(),
            first_update_id: 1,
            final_update_id: 1,
            prev_final_update_id: 0,
            bids: vec![["100.0".into(), "oops".into()]],
            asks: vec![],
        };
        assert!(binance_depth_to_deltas(&update).is_err());
    }
}
