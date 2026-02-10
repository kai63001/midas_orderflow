#![allow(dead_code)]

use std::collections::HashMap;

use crate::config::GuardrailConfig;

/// Enforces signal guardrails: cooldowns, one-shot per level, data quality gates.
pub struct GuardrailEnforcer {
    config: GuardrailConfig,
    /// Last signal time per symbol.
    last_signal_ts: HashMap<String, i64>,
    /// Last signal time per (symbol, tick_index) level.
    level_cooldowns: HashMap<(String, i64), i64>,
    /// Timestamp when data quality issue occurred (signals paused until cooldown expires).
    data_quality_pause_until: i64,
}

impl GuardrailEnforcer {
    pub fn new(config: GuardrailConfig) -> Self {
        Self {
            config,
            last_signal_ts: HashMap::new(),
            level_cooldowns: HashMap::new(),
            data_quality_pause_until: 0,
        }
    }

    /// Check if a signal is allowed for the given symbol at the given price level and time.
    pub fn is_allowed(&self, symbol: &str, tick_index: i64, now_ts: i64) -> GuardrailResult {
        // Data quality gate
        if now_ts < self.data_quality_pause_until {
            let remaining = self.data_quality_pause_until - now_ts;
            return GuardrailResult::Blocked(format!(
                "Data quality pause: {}s remaining",
                remaining / 1000
            ));
        }

        // Symbol cooldown
        if let Some(&last_ts) = self.last_signal_ts.get(symbol) {
            let elapsed_ms = now_ts - last_ts;
            let cooldown_ms = self.config.cooldown_secs as i64 * 1000;
            if elapsed_ms < cooldown_ms {
                let remaining = (cooldown_ms - elapsed_ms) / 1000;
                return GuardrailResult::Blocked(format!(
                    "Symbol cooldown: {}s remaining",
                    remaining
                ));
            }
        }

        // One-shot per level
        let key = (symbol.to_string(), tick_index);
        if let Some(&last_ts) = self.level_cooldowns.get(&key) {
            let elapsed_ms = now_ts - last_ts;
            let one_shot_ms = self.config.one_shot_secs as i64 * 1000;
            if elapsed_ms < one_shot_ms {
                let remaining = (one_shot_ms - elapsed_ms) / 1000;
                return GuardrailResult::Blocked(format!(
                    "One-shot per level: {}s remaining",
                    remaining
                ));
            }
        }

        GuardrailResult::Allowed
    }

    /// Record that a signal was emitted.
    pub fn record_signal(&mut self, symbol: &str, tick_index: i64, ts: i64) {
        self.last_signal_ts.insert(symbol.to_string(), ts);
        self.level_cooldowns
            .insert((symbol.to_string(), tick_index), ts);
    }

    /// Pause signals due to data quality issue.
    pub fn on_data_quality_issue(&mut self, now_ts: i64) {
        self.data_quality_pause_until = now_ts + self.config.data_quality_pause_secs as i64 * 1000;
    }

    /// Clean up old level cooldowns to prevent unbounded memory growth.
    pub fn cleanup(&mut self, now_ts: i64) {
        let one_shot_ms = self.config.one_shot_secs as i64 * 1000;
        self.level_cooldowns
            .retain(|_, ts| now_ts - *ts < one_shot_ms);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GuardrailResult {
    Allowed,
    Blocked(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_config() -> GuardrailConfig {
        GuardrailConfig {
            cooldown_secs: 600,
            one_shot_secs: 2700,
            data_quality_pause_secs: 120,
        }
    }

    #[test]
    fn allows_first_signal() {
        let enforcer = GuardrailEnforcer::new(default_config());
        assert_eq!(
            enforcer.is_allowed("BTCUSDT", 425000, 1_700_000_000_000),
            GuardrailResult::Allowed
        );
    }

    #[test]
    fn blocks_within_cooldown() {
        let mut enforcer = GuardrailEnforcer::new(default_config());
        let ts = 1_700_000_000_000;
        enforcer.record_signal("BTCUSDT", 425000, ts);

        // 5 minutes later (within 10 min cooldown)
        assert!(matches!(
            enforcer.is_allowed("BTCUSDT", 425100, ts + 300_000),
            GuardrailResult::Blocked(_)
        ));

        // 11 minutes later (past cooldown)
        assert_eq!(
            enforcer.is_allowed("BTCUSDT", 425100, ts + 660_000),
            GuardrailResult::Allowed
        );
    }

    #[test]
    fn blocks_same_level_one_shot() {
        let mut enforcer = GuardrailEnforcer::new(default_config());
        let ts = 1_700_000_000_000;
        enforcer.record_signal("BTCUSDT", 425000, ts);

        // 15 minutes later (past cooldown but within 45 min one-shot)
        assert!(matches!(
            enforcer.is_allowed("BTCUSDT", 425000, ts + 900_000),
            GuardrailResult::Blocked(_)
        ));

        // Different level is ok
        assert_eq!(
            enforcer.is_allowed("BTCUSDT", 425100, ts + 900_000),
            GuardrailResult::Allowed
        );
    }

    #[test]
    fn data_quality_pause() {
        let mut enforcer = GuardrailEnforcer::new(default_config());
        let ts = 1_700_000_000_000;
        enforcer.on_data_quality_issue(ts);

        // During pause (120s)
        assert!(matches!(
            enforcer.is_allowed("BTCUSDT", 425000, ts + 60_000),
            GuardrailResult::Blocked(_)
        ));

        // After pause
        assert_eq!(
            enforcer.is_allowed("BTCUSDT", 425000, ts + 130_000),
            GuardrailResult::Allowed
        );
    }
}
