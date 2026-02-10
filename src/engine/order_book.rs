#![allow(dead_code)]

use std::collections::BTreeMap;

use crate::types::{BookDelta, BookSnapshot, Side};

/// L2 order book maintained from snapshots and incremental deltas.
///
/// Prices are stored as tick indices (`i64`) to avoid floating-point key issues.
/// Bids are stored in a `BTreeMap` (ascending order; highest bid = last entry).
/// Asks are stored in a `BTreeMap` (ascending order; lowest ask = first entry).
#[derive(Debug, Clone)]
pub struct OrderBook {
    /// Bid levels: tick_index -> quantity.
    pub bids: BTreeMap<i64, f64>,
    /// Ask levels: tick_index -> quantity.
    pub asks: BTreeMap<i64, f64>,
    /// Minimum price increment for this instrument.
    tick_size: f64,
}

impl OrderBook {
    /// Create a new empty order book with the given tick size.
    pub fn new(tick_size: f64) -> Self {
        Self {
            bids: BTreeMap::new(),
            asks: BTreeMap::new(),
            tick_size,
        }
    }

    /// Convert a price to a tick index.
    #[inline]
    fn price_to_tick(&self, price: f64) -> i64 {
        (price / self.tick_size).round() as i64
    }

    /// Convert a tick index back to a price.
    #[inline]
    fn tick_to_price(&self, tick: i64) -> f64 {
        tick as f64 * self.tick_size
    }

    /// Clear and rebuild the book from a full snapshot.
    pub fn apply_snapshot(&mut self, snap: &BookSnapshot) {
        self.bids.clear();
        self.asks.clear();

        for &(price, qty) in &snap.bids {
            let tick = self.price_to_tick(price);
            if qty > 0.0 {
                self.bids.insert(tick, qty);
            }
        }

        for &(price, qty) in &snap.asks {
            let tick = self.price_to_tick(price);
            if qty > 0.0 {
                self.asks.insert(tick, qty);
            }
        }
    }

    /// Apply an incremental delta update to a single price level.
    ///
    /// If qty is 0 (or negative), the level is removed.
    pub fn apply_delta(&mut self, delta: &BookDelta) {
        let tick = self.price_to_tick(delta.price);
        let side_map = match delta.side {
            Side::Bid => &mut self.bids,
            Side::Ask => &mut self.asks,
        };

        if delta.qty <= 0.0 {
            side_map.remove(&tick);
        } else {
            side_map.insert(tick, delta.qty);
        }
    }

    /// Best bid: highest bid price and its quantity.
    pub fn best_bid(&self) -> Option<(f64, f64)> {
        self.bids
            .iter()
            .next_back()
            .map(|(&tick, &qty)| (self.tick_to_price(tick), qty))
    }

    /// Best ask: lowest ask price and its quantity.
    pub fn best_ask(&self) -> Option<(f64, f64)> {
        self.asks
            .iter()
            .next()
            .map(|(&tick, &qty)| (self.tick_to_price(tick), qty))
    }

    /// Spread (best ask - best bid). Returns `None` if either side is empty.
    pub fn spread(&self) -> Option<f64> {
        match (self.best_bid(), self.best_ask()) {
            (Some((bid, _)), Some((ask, _))) => Some(ask - bid),
            _ => None,
        }
    }

    /// Mid-price: (best_bid + best_ask) / 2. Returns `None` if either side is empty.
    pub fn mid_price(&self) -> Option<f64> {
        match (self.best_bid(), self.best_ask()) {
            (Some((bid, _)), Some((ask, _))) => Some((bid + ask) / 2.0),
            _ => None,
        }
    }

    /// Top N bid levels, sorted from highest (best) to lowest price.
    pub fn bids_depth(&self, levels: usize) -> Vec<(f64, f64)> {
        self.bids
            .iter()
            .rev()
            .take(levels)
            .map(|(&tick, &qty)| (self.tick_to_price(tick), qty))
            .collect()
    }

    /// Top N ask levels, sorted from lowest (best) to highest price.
    pub fn asks_depth(&self, levels: usize) -> Vec<(f64, f64)> {
        self.asks
            .iter()
            .take(levels)
            .map(|(&tick, &qty)| (self.tick_to_price(tick), qty))
            .collect()
    }

    /// Total bid quantity across all levels.
    pub fn total_bid_qty(&self) -> f64 {
        self.bids.values().sum()
    }

    /// Total ask quantity across all levels.
    pub fn total_ask_qty(&self) -> f64 {
        self.asks.values().sum()
    }

    /// Number of bid levels.
    pub fn bid_levels_count(&self) -> usize {
        self.bids.len()
    }

    /// Number of ask levels.
    pub fn ask_levels_count(&self) -> usize {
        self.asks.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BookDelta, BookSnapshot, Side};

    fn make_snapshot() -> BookSnapshot {
        BookSnapshot {
            ts: 1_700_000_000_000,
            bids: vec![(42_500.0, 1.0), (42_499.9, 2.5), (42_499.8, 0.5)],
            asks: vec![(42_500.1, 0.8), (42_500.2, 3.0), (42_500.3, 1.2)],
        }
    }

    #[test]
    fn new_book_is_empty() {
        let book = OrderBook::new(0.1);
        assert!(book.bids.is_empty());
        assert!(book.asks.is_empty());
        assert!(book.best_bid().is_none());
        assert!(book.best_ask().is_none());
        assert!(book.spread().is_none());
        assert!(book.mid_price().is_none());
    }

    #[test]
    fn apply_snapshot_populates_book() {
        let mut book = OrderBook::new(0.1);
        let snap = make_snapshot();
        book.apply_snapshot(&snap);

        assert_eq!(book.bid_levels_count(), 3);
        assert_eq!(book.ask_levels_count(), 3);
    }

    #[test]
    fn best_bid_and_ask() {
        let mut book = OrderBook::new(0.1);
        book.apply_snapshot(&make_snapshot());

        let (bid_price, bid_qty) = book.best_bid().expect("should have best bid");
        assert!((bid_price - 42_500.0).abs() < 1e-9);
        assert!((bid_qty - 1.0).abs() < f64::EPSILON);

        let (ask_price, ask_qty) = book.best_ask().expect("should have best ask");
        assert!((ask_price - 42_500.1).abs() < 1e-9);
        assert!((ask_qty - 0.8).abs() < f64::EPSILON);
    }

    #[test]
    fn spread_and_mid_price() {
        let mut book = OrderBook::new(0.1);
        book.apply_snapshot(&make_snapshot());

        let spread = book.spread().expect("should have spread");
        assert!((spread - 0.1).abs() < 1e-9);

        let mid = book.mid_price().expect("should have mid price");
        assert!((mid - 42_500.05).abs() < 1e-9);
    }

    #[test]
    fn apply_delta_add_level() {
        let mut book = OrderBook::new(0.1);
        book.apply_snapshot(&make_snapshot());

        // Add a new bid level below existing
        let delta = BookDelta {
            ts: 1_700_000_000_100,
            side: Side::Bid,
            price: 42_499.7,
            qty: 5.0,
        };
        book.apply_delta(&delta);
        assert_eq!(book.bid_levels_count(), 4);
    }

    #[test]
    fn apply_delta_update_level() {
        let mut book = OrderBook::new(0.1);
        book.apply_snapshot(&make_snapshot());

        // Update existing bid level
        let delta = BookDelta {
            ts: 1_700_000_000_100,
            side: Side::Bid,
            price: 42_500.0,
            qty: 10.0,
        };
        book.apply_delta(&delta);
        assert_eq!(book.bid_levels_count(), 3); // same count

        let (_, qty) = book.best_bid().expect("bid");
        assert!((qty - 10.0).abs() < f64::EPSILON);
    }

    #[test]
    fn apply_delta_remove_level() {
        let mut book = OrderBook::new(0.1);
        book.apply_snapshot(&make_snapshot());

        // Remove best bid
        let delta = BookDelta {
            ts: 1_700_000_000_100,
            side: Side::Bid,
            price: 42_500.0,
            qty: 0.0,
        };
        book.apply_delta(&delta);
        assert_eq!(book.bid_levels_count(), 2);

        let (bid_price, _) = book.best_bid().expect("bid");
        assert!((bid_price - 42_499.9).abs() < 1e-9);
    }

    #[test]
    fn apply_delta_remove_ask_level() {
        let mut book = OrderBook::new(0.1);
        book.apply_snapshot(&make_snapshot());

        let delta = BookDelta {
            ts: 1_700_000_000_100,
            side: Side::Ask,
            price: 42_500.1,
            qty: 0.0,
        };
        book.apply_delta(&delta);
        assert_eq!(book.ask_levels_count(), 2);

        let (ask_price, _) = book.best_ask().expect("ask");
        assert!((ask_price - 42_500.2).abs() < 1e-9);
    }

    #[test]
    fn bids_depth_ordering() {
        let mut book = OrderBook::new(0.1);
        book.apply_snapshot(&make_snapshot());

        let depth = book.bids_depth(2);
        assert_eq!(depth.len(), 2);
        // First should be best (highest) bid
        assert!((depth[0].0 - 42_500.0).abs() < 1e-9);
        assert!((depth[1].0 - 42_499.9).abs() < 1e-9);
    }

    #[test]
    fn asks_depth_ordering() {
        let mut book = OrderBook::new(0.1);
        book.apply_snapshot(&make_snapshot());

        let depth = book.asks_depth(2);
        assert_eq!(depth.len(), 2);
        // First should be best (lowest) ask
        assert!((depth[0].0 - 42_500.1).abs() < 1e-9);
        assert!((depth[1].0 - 42_500.2).abs() < 1e-9);
    }

    #[test]
    fn depth_with_more_levels_than_exist() {
        let mut book = OrderBook::new(0.1);
        book.apply_snapshot(&make_snapshot());

        let depth = book.bids_depth(100);
        assert_eq!(depth.len(), 3);
    }

    #[test]
    fn snapshot_replaces_previous_data() {
        let mut book = OrderBook::new(0.1);
        book.apply_snapshot(&make_snapshot());

        // Apply a completely different snapshot
        let snap2 = BookSnapshot {
            ts: 1_700_000_001_000,
            bids: vec![(42_400.0, 5.0)],
            asks: vec![(42_401.0, 3.0)],
        };
        book.apply_snapshot(&snap2);

        assert_eq!(book.bid_levels_count(), 1);
        assert_eq!(book.ask_levels_count(), 1);

        let (bid_price, _) = book.best_bid().expect("bid");
        assert!((bid_price - 42_400.0).abs() < 1e-9);
    }

    #[test]
    fn zero_qty_in_snapshot_ignored() {
        let mut book = OrderBook::new(0.1);
        let snap = BookSnapshot {
            ts: 1_700_000_000_000,
            bids: vec![(42_500.0, 0.0), (42_499.0, 1.0)],
            asks: vec![(42_501.0, 0.0), (42_502.0, 2.0)],
        };
        book.apply_snapshot(&snap);

        assert_eq!(book.bid_levels_count(), 1);
        assert_eq!(book.ask_levels_count(), 1);
    }

    #[test]
    fn total_quantities() {
        let mut book = OrderBook::new(0.1);
        book.apply_snapshot(&make_snapshot());

        let total_bid = book.total_bid_qty();
        assert!((total_bid - 4.0).abs() < f64::EPSILON); // 1.0 + 2.5 + 0.5

        let total_ask = book.total_ask_qty();
        assert!((total_ask - 5.0).abs() < f64::EPSILON); // 0.8 + 3.0 + 1.2
    }

    #[test]
    fn tick_price_conversion_roundtrip() {
        let book = OrderBook::new(0.1);
        let price = 42_500.3;
        let tick = book.price_to_tick(price);
        let back = book.tick_to_price(tick);
        assert!((back - price).abs() < 1e-9);
    }
}
