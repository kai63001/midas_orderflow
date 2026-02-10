#![allow(dead_code)]

use std::collections::BTreeMap;

/// A liquidity level tracked by the levels engine.
#[derive(Debug, Clone)]
pub struct LiquidityLevel {
    /// Price of the level.
    pub price: f64,
    /// Tick index for this price.
    pub tick_index: i64,
    /// Overall strength score (0-100).
    pub strength_score: f64,
    /// Persistence: how long the level has been present.
    pub persistence_score: f64,
    /// Rate at which resting qty is being pulled (removed).
    pub pull_rate: f64,
    /// Rate at which resting qty is being stacked (added).
    pub stack_rate: f64,
    /// Last time this level was updated.
    pub last_updated_ts: i64,
    /// Tags describing the source of this level.
    pub tags: Vec<LevelTag>,
}

/// Tags for level classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelTag {
    Vah,
    Val,
    Poc,
    Hvn,
    Lvn,
    HeatmapBand,
    AbsorbZone,
    StackedImbalance,
}

impl std::fmt::Display for LevelTag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Vah => write!(f, "VAH"),
            Self::Val => write!(f, "VAL"),
            Self::Poc => write!(f, "POC"),
            Self::Hvn => write!(f, "HVN"),
            Self::Lvn => write!(f, "LVN"),
            Self::HeatmapBand => write!(f, "BAND"),
            Self::AbsorbZone => write!(f, "ABSORB"),
            Self::StackedImbalance => write!(f, "STACK_IMB"),
        }
    }
}

/// Shared liquidity levels engine combining multiple sources.
pub struct LiquidityMap {
    levels: BTreeMap<i64, LiquidityLevel>, // tick_index → level
    tick_size: f64,
    decay_rate: f64, // strength decay per update cycle
}

impl LiquidityMap {
    pub fn new(tick_size: f64) -> Self {
        Self {
            levels: BTreeMap::new(),
            tick_size,
            decay_rate: 0.98,
        }
    }

    /// Add or update a level from a specific source.
    pub fn update_level(
        &mut self,
        price: f64,
        strength: f64,
        persistence: f64,
        tag: LevelTag,
        ts: i64,
    ) {
        let tick = (price / self.tick_size).round() as i64;

        let level = self.levels.entry(tick).or_insert_with(|| LiquidityLevel {
            price,
            tick_index: tick,
            strength_score: 0.0,
            persistence_score: 0.0,
            pull_rate: 0.0,
            stack_rate: 0.0,
            last_updated_ts: ts,
            tags: Vec::new(),
        });

        // Combine strength scores (max of existing and new)
        level.strength_score = level.strength_score.max(strength).min(100.0);
        level.persistence_score = level.persistence_score.max(persistence);
        level.last_updated_ts = ts;

        if !level.tags.contains(&tag) {
            level.tags.push(tag);
        }
    }

    /// Update pull/stack rates for a level.
    pub fn update_rates(&mut self, price: f64, pull_rate: f64, stack_rate: f64) {
        let tick = (price / self.tick_size).round() as i64;
        if let Some(level) = self.levels.get_mut(&tick) {
            level.pull_rate = pull_rate;
            level.stack_rate = stack_rate;
        }
    }

    /// Decay all levels (call periodically to age out stale levels).
    pub fn decay(&mut self) {
        self.levels.retain(|_, level| {
            level.strength_score *= self.decay_rate;
            level.strength_score > 5.0 // remove very weak levels
        });
    }

    /// Get all levels sorted by strength (strongest first).
    pub fn strongest_levels(&self, max_count: usize) -> Vec<&LiquidityLevel> {
        let mut levels: Vec<_> = self.levels.values().collect();
        levels.sort_by(|a, b| {
            b.strength_score
                .partial_cmp(&a.strength_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        levels.truncate(max_count);
        levels
    }

    /// Get levels in a price range.
    pub fn levels_in_range(&self, low_tick: i64, high_tick: i64) -> Vec<&LiquidityLevel> {
        self.levels
            .range(low_tick..=high_tick)
            .map(|(_, l)| l)
            .collect()
    }

    /// Get all levels as (price, strength) pairs for signal context.
    pub fn as_price_strength_pairs(&self) -> Vec<(f64, f64)> {
        self.levels
            .values()
            .map(|l| (l.price, l.strength_score))
            .collect()
    }

    pub fn level_count(&self) -> usize {
        self.levels.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_query_levels() {
        let mut map = LiquidityMap::new(0.10);

        map.update_level(42_500.0, 80.0, 50.0, LevelTag::Poc, 1000);
        map.update_level(42_600.0, 60.0, 30.0, LevelTag::Vah, 1000);
        map.update_level(42_400.0, 70.0, 40.0, LevelTag::Val, 1000);

        assert_eq!(map.level_count(), 3);

        let strongest = map.strongest_levels(2);
        assert_eq!(strongest.len(), 2);
        assert!((strongest[0].price - 42_500.0).abs() < 0.01); // POC is strongest
    }

    #[test]
    fn level_decay() {
        let mut map = LiquidityMap::new(0.10);
        map.update_level(42_500.0, 10.0, 10.0, LevelTag::HeatmapBand, 1000);

        // Decay until removed
        for _ in 0..100 {
            map.decay();
        }
        assert_eq!(map.level_count(), 0);
    }

    #[test]
    fn tag_deduplication() {
        let mut map = LiquidityMap::new(0.10);
        map.update_level(42_500.0, 80.0, 50.0, LevelTag::Poc, 1000);
        map.update_level(42_500.0, 90.0, 60.0, LevelTag::Poc, 2000); // same tag

        let levels = map.strongest_levels(10);
        assert_eq!(levels.len(), 1);
        // Tags not duplicated
        assert_eq!(
            levels[0]
                .tags
                .iter()
                .filter(|t| **t == LevelTag::Poc)
                .count(),
            1
        );
        // Strength is max
        assert!((levels[0].strength_score - 90.0).abs() < f64::EPSILON);
    }
}
