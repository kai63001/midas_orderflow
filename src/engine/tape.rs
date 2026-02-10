#![allow(dead_code)]

use std::collections::VecDeque;

use crate::types::Trade;

/// Ring-buffer style recorder for recent trades.
///
/// Maintains a bounded `VecDeque` of trades. When full, the oldest
/// trade is evicted to make room for new ones.
#[derive(Debug, Clone)]
pub struct TapeRecorder {
    /// Recent trades, oldest at front, newest at back.
    trades: VecDeque<Trade>,
    /// Maximum number of trades to retain.
    max_size: usize,
}

impl TapeRecorder {
    /// Create a new tape recorder with the given capacity.
    pub fn new(max_size: usize) -> Self {
        Self {
            trades: VecDeque::with_capacity(max_size.min(8192)),
            max_size,
        }
    }

    /// Record a new trade. If the buffer is full, the oldest trade is evicted.
    pub fn push(&mut self, trade: Trade) {
        if self.trades.len() >= self.max_size {
            self.trades.pop_front();
        }
        self.trades.push_back(trade);
    }

    /// Number of trades currently in the buffer.
    pub fn len(&self) -> usize {
        self.trades.len()
    }

    /// Whether the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.trades.is_empty()
    }

    /// Iterator over all trades, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = &Trade> {
        self.trades.iter()
    }

    /// Iterator over all trades, newest first.
    pub fn iter_rev(&self) -> impl Iterator<Item = &Trade> {
        self.trades.iter().rev()
    }

    /// Get the most recent N trades as a `Vec`, newest first.
    ///
    /// Returns fewer than `n` if the buffer has fewer entries.
    pub fn recent(&self, n: usize) -> Vec<&Trade> {
        self.trades.iter().rev().take(n).collect()
    }

    /// Get all trades as a `Vec` (oldest first). Useful for snapshot building.
    pub fn to_vec(&self) -> Vec<Trade> {
        self.trades.iter().copied().collect()
    }

    /// Access the most recent trade, if any.
    pub fn last(&self) -> Option<&Trade> {
        self.trades.back()
    }

    /// Access the oldest trade, if any.
    pub fn first(&self) -> Option<&Trade> {
        self.trades.front()
    }

    /// Clear all trades from the buffer.
    pub fn clear(&mut self) {
        self.trades.clear();
    }

    /// Maximum capacity of the buffer.
    pub fn capacity(&self) -> usize {
        self.max_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Side, Trade};

    fn make_trade(ts: i64, price: f64) -> Trade {
        Trade {
            ts,
            price,
            qty: 1.0,
            side: Side::Ask,
        }
    }

    #[test]
    fn new_tape_is_empty() {
        let tape = TapeRecorder::new(100);
        assert!(tape.is_empty());
        assert_eq!(tape.len(), 0);
        assert!(tape.last().is_none());
        assert!(tape.first().is_none());
    }

    #[test]
    fn push_and_len() {
        let mut tape = TapeRecorder::new(100);
        tape.push(make_trade(1000, 100.0));
        tape.push(make_trade(2000, 101.0));
        tape.push(make_trade(3000, 102.0));

        assert_eq!(tape.len(), 3);
        assert!(!tape.is_empty());
    }

    #[test]
    fn evicts_oldest_when_full() {
        let mut tape = TapeRecorder::new(3);

        tape.push(make_trade(1000, 100.0));
        tape.push(make_trade(2000, 101.0));
        tape.push(make_trade(3000, 102.0));
        assert_eq!(tape.len(), 3);

        // Push a 4th trade — oldest (ts=1000) should be evicted.
        tape.push(make_trade(4000, 103.0));
        assert_eq!(tape.len(), 3);

        let oldest = tape.first().expect("has trades");
        assert_eq!(oldest.ts, 2000);

        let newest = tape.last().expect("has trades");
        assert_eq!(newest.ts, 4000);
    }

    #[test]
    fn recent_returns_newest_first() {
        let mut tape = TapeRecorder::new(100);
        tape.push(make_trade(1000, 100.0));
        tape.push(make_trade(2000, 101.0));
        tape.push(make_trade(3000, 102.0));

        let recent = tape.recent(2);
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].ts, 3000); // newest
        assert_eq!(recent[1].ts, 2000);
    }

    #[test]
    fn recent_more_than_available() {
        let mut tape = TapeRecorder::new(100);
        tape.push(make_trade(1000, 100.0));

        let recent = tape.recent(10);
        assert_eq!(recent.len(), 1);
    }

    #[test]
    fn to_vec_oldest_first() {
        let mut tape = TapeRecorder::new(100);
        tape.push(make_trade(1000, 100.0));
        tape.push(make_trade(2000, 101.0));
        tape.push(make_trade(3000, 102.0));

        let vec = tape.to_vec();
        assert_eq!(vec.len(), 3);
        assert_eq!(vec[0].ts, 1000); // oldest
        assert_eq!(vec[2].ts, 3000); // newest
    }

    #[test]
    fn iter_oldest_first() {
        let mut tape = TapeRecorder::new(100);
        tape.push(make_trade(1000, 100.0));
        tape.push(make_trade(2000, 101.0));

        let timestamps: Vec<i64> = tape.iter().map(|t| t.ts).collect();
        assert_eq!(timestamps, vec![1000, 2000]);
    }

    #[test]
    fn iter_rev_newest_first() {
        let mut tape = TapeRecorder::new(100);
        tape.push(make_trade(1000, 100.0));
        tape.push(make_trade(2000, 101.0));

        let timestamps: Vec<i64> = tape.iter_rev().map(|t| t.ts).collect();
        assert_eq!(timestamps, vec![2000, 1000]);
    }

    #[test]
    fn clear_empties_buffer() {
        let mut tape = TapeRecorder::new(100);
        tape.push(make_trade(1000, 100.0));
        tape.push(make_trade(2000, 101.0));
        tape.clear();

        assert!(tape.is_empty());
        assert_eq!(tape.len(), 0);
    }

    #[test]
    fn capacity_matches_config() {
        let tape = TapeRecorder::new(500);
        assert_eq!(tape.capacity(), 500);
    }
}
