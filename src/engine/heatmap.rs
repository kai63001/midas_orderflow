#![allow(dead_code)]

use std::collections::BTreeMap;

use crate::engine::snapshot::HeatmapSnapshotTile;
use crate::types::{BookDelta, Side};

/// A single heatmap tile representing resting liquidity at a price/time bucket.
#[derive(Debug, Clone, Copy, Default)]
pub struct HeatmapTile {
    /// Cumulative resting quantity seen at this level.
    pub cumulative_qty: f64,
    /// Number of times this level was updated.
    pub update_count: u32,
    /// Whether this level was recently swept (qty dropped sharply).
    pub swept: bool,
    /// How many consecutive time buckets this tick has appeared.
    pub persistence_count: u32,
}

/// Time bucket index (quantized timestamp).
type TimeBucket = i64;
/// Price tick index.
type TickIndex = i64;

/// Tile-based heatmap engine tracking resting liquidity over time.
pub struct HeatmapEngine {
    /// time_bucket → (tick_index → tile)
    tiles: BTreeMap<TimeBucket, BTreeMap<TickIndex, HeatmapTile>>,
    tick_size: f64,
    /// Time bucket size in milliseconds.
    bucket_ms: i64,
    /// Previous qty at each price level for sweep detection.
    prev_qty: BTreeMap<TickIndex, f64>,
    /// Maximum number of time buckets to retain.
    max_buckets: usize,
    /// Track the last bucket we processed for persistence calculation.
    last_bucket: i64,
}

impl HeatmapEngine {
    pub fn new(tick_size: f64, bucket_ms: i64, max_buckets: usize) -> Self {
        Self {
            tiles: BTreeMap::new(),
            tick_size,
            bucket_ms,
            prev_qty: BTreeMap::new(),
            max_buckets,
            last_bucket: 0,
        }
    }

    /// Get the tick size.
    pub fn tick_size(&self) -> f64 {
        self.tick_size
    }

    /// Get bucket duration in ms.
    pub fn bucket_ms(&self) -> i64 {
        self.bucket_ms
    }

    /// Update a single price level from a book delta.
    pub fn on_delta(&mut self, delta: &BookDelta) {
        let tick = (delta.price / self.tick_size).round() as i64;
        let bucket = delta.ts / self.bucket_ms;

        let prev = self.prev_qty.get(&tick).copied().unwrap_or(0.0);

        // Sweep detection: qty dropped by more than 80%
        let swept = prev > 1.0 && delta.qty < prev * 0.2;

        // Compute persistence: if this tick appeared in the previous bucket, increment.
        let persistence = if bucket > self.last_bucket {
            if let Some(prev_tiles) = self.tiles.get(&(bucket - 1)) {
                if prev_tiles.contains_key(&tick) {
                    let prev_p = prev_tiles
                        .get(&tick)
                        .map(|t| t.persistence_count)
                        .unwrap_or(0);
                    prev_p + 1
                } else {
                    1
                }
            } else {
                1
            }
        } else {
            // Same bucket — keep existing persistence.
            self.tiles
                .get(&bucket)
                .and_then(|t| t.get(&tick))
                .map(|t| t.persistence_count)
                .unwrap_or(1)
        };

        let time_tiles = self.tiles.entry(bucket).or_default();
        let tile = time_tiles.entry(tick).or_default();
        tile.cumulative_qty += delta.qty;
        tile.update_count += 1;
        tile.persistence_count = persistence;
        if swept {
            tile.swept = true;
        }

        // Update previous qty tracker
        if delta.qty > 0.0 {
            self.prev_qty.insert(tick, delta.qty);
        } else {
            self.prev_qty.remove(&tick);
        }

        self.last_bucket = bucket;

        // Evict old buckets
        while self.tiles.len() > self.max_buckets {
            self.tiles.pop_first();
        }
    }

    /// Batch update from a set of book levels (e.g., after snapshot).
    pub fn on_book_levels(&mut self, ts: i64, side: Side, levels: &[(f64, f64)]) {
        let bucket = ts / self.bucket_ms;
        let time_tiles = self.tiles.entry(bucket).or_default();

        for &(price, qty) in levels {
            let tick = (price / self.tick_size).round() as i64;
            let tile = time_tiles.entry(tick).or_default();
            tile.cumulative_qty += qty;
            tile.update_count += 1;
            if tile.persistence_count == 0 {
                tile.persistence_count = 1;
            }

            if qty > 0.0 {
                self.prev_qty.insert(tick, qty);
            }
        }
        let _ = side; // used to differentiate in future if needed
    }

    /// Get tiles for a time range (for rendering).
    pub fn tiles_in_range(
        &self,
        start_bucket: i64,
        end_bucket: i64,
    ) -> Vec<(TimeBucket, &BTreeMap<TickIndex, HeatmapTile>)> {
        self.tiles
            .range(start_bucket..=end_bucket)
            .map(|(&b, tiles)| (b, tiles))
            .collect()
    }

    /// Get the maximum cumulative quantity across all visible tiles (for color normalization).
    pub fn max_qty_in_range(&self, start_bucket: i64, end_bucket: i64) -> f64 {
        let mut max = 0.0_f64;
        for (_, tiles) in self.tiles.range(start_bucket..=end_bucket) {
            for tile in tiles.values() {
                max = max.max(tile.cumulative_qty);
            }
        }
        max
    }

    /// Find swept levels in a time range.
    pub fn swept_levels_in_range(
        &self,
        start_bucket: i64,
        end_bucket: i64,
    ) -> Vec<(TimeBucket, TickIndex)> {
        let mut swept = Vec::new();
        for (&bucket, tiles) in self.tiles.range(start_bucket..=end_bucket) {
            for (&tick, tile) in tiles {
                if tile.swept {
                    swept.push((bucket, tick));
                }
            }
        }
        swept
    }

    /// Export all tiles as a flat Vec for snapshot transfer.
    /// Returns (tiles, max_qty).
    pub fn to_snapshot_tiles(&self) -> (Vec<HeatmapSnapshotTile>, f64) {
        let mut flat = Vec::with_capacity(self.tiles.len() * 20);
        let mut max_qty = 0.0_f64;

        for (&bucket, tick_tiles) in &self.tiles {
            for (&tick, tile) in tick_tiles {
                max_qty = max_qty.max(tile.cumulative_qty);
                flat.push(HeatmapSnapshotTile {
                    time_bucket: bucket,
                    tick_index: tick,
                    cumulative_qty: tile.cumulative_qty,
                    update_count: tile.update_count,
                    persistence_count: tile.persistence_count,
                    swept: tile.swept,
                });
            }
        }

        (flat, max_qty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_delta_tracking() {
        let mut engine = HeatmapEngine::new(0.10, 1000, 100);

        engine.on_delta(&BookDelta {
            ts: 1_000,
            side: Side::Bid,
            price: 42_500.0,
            qty: 5.0,
        });

        engine.on_delta(&BookDelta {
            ts: 1_500,
            side: Side::Bid,
            price: 42_500.0,
            qty: 3.0,
        });

        let tiles = engine.tiles_in_range(1, 1);
        assert_eq!(tiles.len(), 1);

        let tick = (42_500.0_f64 / 0.10).round() as i64;
        let tile = tiles[0].1.get(&tick).unwrap();
        assert!((tile.cumulative_qty - 8.0).abs() < f64::EPSILON);
        assert_eq!(tile.update_count, 2);
    }

    #[test]
    fn sweep_detection() {
        let mut engine = HeatmapEngine::new(0.10, 1000, 100);

        // Large qty first
        engine.on_delta(&BookDelta {
            ts: 1_000,
            side: Side::Ask,
            price: 42_500.0,
            qty: 10.0,
        });

        // Qty drops sharply (swept)
        engine.on_delta(&BookDelta {
            ts: 1_100,
            side: Side::Ask,
            price: 42_500.0,
            qty: 0.5,
        });

        let swept = engine.swept_levels_in_range(1, 1);
        assert!(!swept.is_empty());
    }

    #[test]
    fn bucket_eviction() {
        let mut engine = HeatmapEngine::new(0.10, 1000, 3);

        for i in 0..5 {
            engine.on_delta(&BookDelta {
                ts: i * 1000,
                side: Side::Bid,
                price: 42_500.0,
                qty: 1.0,
            });
        }

        assert!(engine.tiles.len() <= 3);
    }

    #[test]
    fn snapshot_export() {
        let mut engine = HeatmapEngine::new(0.10, 1000, 100);

        engine.on_delta(&BookDelta {
            ts: 1_000,
            side: Side::Bid,
            price: 42_500.0,
            qty: 5.0,
        });
        engine.on_delta(&BookDelta {
            ts: 2_000,
            side: Side::Ask,
            price: 42_500.1,
            qty: 3.0,
        });

        let (tiles, max_qty) = engine.to_snapshot_tiles();
        assert!(!tiles.is_empty());
        assert!(max_qty > 0.0);
    }

    #[test]
    fn persistence_tracking() {
        let mut engine = HeatmapEngine::new(0.10, 1000, 100);

        // Bucket 1
        engine.on_delta(&BookDelta {
            ts: 1_000,
            side: Side::Bid,
            price: 42_500.0,
            qty: 5.0,
        });

        // Bucket 2 — same tick, should increment persistence
        engine.on_delta(&BookDelta {
            ts: 2_000,
            side: Side::Bid,
            price: 42_500.0,
            qty: 4.0,
        });

        let tick = (42_500.0_f64 / 0.10).round() as i64;
        let tiles = engine.tiles_in_range(2, 2);
        let tile = tiles[0].1.get(&tick).unwrap();
        assert!(tile.persistence_count >= 2);
    }
}
