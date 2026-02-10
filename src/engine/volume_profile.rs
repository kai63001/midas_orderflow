#![allow(dead_code)]

use std::collections::BTreeMap;

use crate::types::Bar;

/// Volume at each price level within a session.
#[derive(Debug, Clone)]
pub struct VolumeProfile {
    /// tick_index → total volume
    levels: BTreeMap<i64, f64>,
    tick_size: f64,
    total_volume: f64,
}

/// Key levels derived from volume profile.
#[derive(Debug, Clone)]
pub struct ProfileLevels {
    /// Point of Control — price with highest volume.
    pub poc: f64,
    /// Value Area High — upper boundary of 70% volume.
    pub vah: f64,
    /// Value Area Low — lower boundary of 70% volume.
    pub val: f64,
    /// High Volume Nodes — prices with volume > 1.5x average.
    pub hvn: Vec<f64>,
    /// Low Volume Nodes — prices with volume < 0.5x average.
    pub lvn: Vec<f64>,
}

impl VolumeProfile {
    pub fn new(tick_size: f64) -> Self {
        Self {
            levels: BTreeMap::new(),
            tick_size,
            total_volume: 0.0,
        }
    }

    /// Add volume from a bar (distribute evenly across the bar's range).
    pub fn add_bar(&mut self, bar: &Bar) {
        let low_tick = (bar.ohlc.low / self.tick_size).round() as i64;
        let high_tick = (bar.ohlc.high / self.tick_size).round() as i64;

        let range = (high_tick - low_tick + 1).max(1) as f64;
        let vol_per_level = bar.volume / range;

        for tick in low_tick..=high_tick {
            *self.levels.entry(tick).or_insert(0.0) += vol_per_level;
        }
        self.total_volume += bar.volume;
    }

    /// Compute key profile levels.
    pub fn compute_levels(&self) -> Option<ProfileLevels> {
        if self.levels.is_empty() {
            return None;
        }

        // Find POC (highest volume tick)
        let (&poc_tick, _) = self
            .levels
            .iter()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))?;

        let poc_price = poc_tick as f64 * self.tick_size;

        // Value Area: 70% of total volume centered on POC
        let target_volume = self.total_volume * 0.70;
        let mut va_volume = *self.levels.get(&poc_tick).unwrap_or(&0.0);
        let mut va_low_tick = poc_tick;
        let mut va_high_tick = poc_tick;

        while va_volume < target_volume {
            // Expand whichever side has more volume
            let low_vol = self.levels.get(&(va_low_tick - 1)).copied().unwrap_or(0.0);
            let high_vol = self.levels.get(&(va_high_tick + 1)).copied().unwrap_or(0.0);

            if low_vol == 0.0 && high_vol == 0.0 {
                break;
            }

            if low_vol >= high_vol {
                va_low_tick -= 1;
                va_volume += low_vol;
            } else {
                va_high_tick += 1;
                va_volume += high_vol;
            }
        }

        let vah = va_high_tick as f64 * self.tick_size;
        let val = va_low_tick as f64 * self.tick_size;

        // HVN / LVN
        let avg_vol = self.total_volume / self.levels.len() as f64;
        let hvn: Vec<f64> = self
            .levels
            .iter()
            .filter(|(_, v)| **v > avg_vol * 1.5)
            .map(|(&tick, _)| tick as f64 * self.tick_size)
            .collect();

        let lvn: Vec<f64> = self
            .levels
            .iter()
            .filter(|(_, v)| **v < avg_vol * 0.5 && **v > 0.0)
            .map(|(&tick, _)| tick as f64 * self.tick_size)
            .collect();

        Some(ProfileLevels {
            poc: poc_price,
            vah,
            val,
            hvn,
            lvn,
        })
    }

    /// Reset the profile (e.g., for new session).
    pub fn reset(&mut self) {
        self.levels.clear();
        self.total_volume = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{BarType, Ohlc};

    fn make_bar(low: f64, high: f64, volume: f64) -> Bar {
        Bar {
            start_ts: 0,
            end_ts: 0,
            ohlc: Ohlc::new(low, high, low, high),
            volume,
            delta: 0.0,
            vwap: (low + high) / 2.0,
            trade_count: 10,
            bar_type: BarType::Time,
        }
    }

    #[test]
    fn poc_detection() {
        let mut profile = VolumeProfile::new(1.0);

        // Most volume at 100
        profile.add_bar(&make_bar(99.0, 101.0, 30.0));
        profile.add_bar(&make_bar(100.0, 100.0, 100.0)); // concentrated at 100
        profile.add_bar(&make_bar(99.0, 101.0, 20.0));

        let levels = profile.compute_levels().unwrap();
        assert!((levels.poc - 100.0).abs() < 1.0);
    }

    #[test]
    fn value_area_contains_poc() {
        let mut profile = VolumeProfile::new(1.0);

        for i in 90..=110 {
            let vol = if (i as f64 - 100.0).abs() < 3.0 {
                50.0
            } else {
                10.0
            };
            profile.add_bar(&make_bar(i as f64, i as f64, vol));
        }

        let levels = profile.compute_levels().unwrap();
        assert!(levels.val <= levels.poc);
        assert!(levels.vah >= levels.poc);
    }

    #[test]
    fn empty_profile() {
        let profile = VolumeProfile::new(1.0);
        assert!(profile.compute_levels().is_none());
    }
}
