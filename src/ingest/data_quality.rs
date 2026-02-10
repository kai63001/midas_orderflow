#![allow(dead_code)]

//! Data quality tracking for the ingest pipeline.
//!
//! Monitors L2 depth update sequence continuity and detects gaps that
//! require re-synchronization via a fresh snapshot.

use crate::types::{DataQualityEvent, DataQualitySeverity};

/// Tracks the quality and continuity of the ingest data stream.
#[derive(Debug)]
pub struct DataQualityState {
    /// The last successfully processed `final_update_id` from a depth update.
    /// `None` if no depth updates have been processed yet.
    last_update_id: Option<u64>,

    /// Whether the book state is synchronized (snapshot applied, no gaps).
    is_synced: bool,

    /// Timestamp (ms) of the last received event (any type).
    last_event_ts: i64,

    /// Running count of detected sequence gaps since creation / last reset.
    gap_count: u32,

    /// Whether a resync (new snapshot) has been requested but not yet completed.
    resync_pending: bool,
}

impl DataQualityState {
    /// Create a new unsynced state.
    pub fn new() -> Self {
        Self {
            last_update_id: None,
            is_synced: false,
            last_event_ts: 0,
            gap_count: 0,
            resync_pending: false,
        }
    }

    /// Check whether a depth update is in sequence.
    ///
    /// Binance Futures depth update sequencing rule:
    /// - The first update after a snapshot must have `U <= lastUpdateId + 1` and
    ///   `u >= lastUpdateId + 1`.
    /// - Subsequent updates must have `pu == previous_u` (i.e., `prev_final_update_id`
    ///   matches our last processed `final_update_id`).
    ///
    /// This method uses a simplified check:
    /// - If we have a `last_update_id`, then `first_update_id` must be at most
    ///   `last_update_id + 1` (no gap).
    /// - If `first_update_id > last_update_id + 1`, there is a gap.
    ///
    /// Returns `true` if the update is valid and in sequence, `false` if a gap
    /// was detected.
    pub fn check_depth_update(&mut self, first_update_id: u64, final_update_id: u64) -> bool {
        match self.last_update_id {
            Some(last_id) => {
                if first_update_id > last_id + 1 {
                    // Gap detected: we missed some updates.
                    self.gap_count += 1;
                    self.is_synced = false;
                    self.resync_pending = true;
                    tracing::warn!(
                        "Depth sequence gap: last_id={}, incoming first_id={}, gap={}",
                        last_id,
                        first_update_id,
                        first_update_id - last_id - 1
                    );
                    return false;
                }
                // Valid sequence (or overlapping, which is fine — we just update).
                self.last_update_id = Some(final_update_id);
                true
            }
            None => {
                // First update: no previous state, accept it.
                self.last_update_id = Some(final_update_id);
                true
            }
        }
    }

    /// Called after a snapshot has been applied successfully.
    ///
    /// Resets the sequence tracking to the snapshot's `last_update_id`.
    pub fn on_snapshot(&mut self, last_update_id: u64) {
        self.last_update_id = Some(last_update_id);
        self.is_synced = true;
        self.resync_pending = false;
        tracing::info!("Book synced at snapshot last_update_id={}", last_update_id);
    }

    /// Whether a resync (fresh snapshot) is needed.
    pub fn needs_resync(&self) -> bool {
        !self.is_synced || self.resync_pending
    }

    /// Whether the book is currently synchronized.
    pub fn is_synced(&self) -> bool {
        self.is_synced
    }

    /// Total number of gaps detected.
    pub fn gap_count(&self) -> u32 {
        self.gap_count
    }

    /// Get the last processed update ID.
    pub fn last_update_id(&self) -> Option<u64> {
        self.last_update_id
    }

    /// Update the timestamp of the last received event.
    pub fn touch(&mut self, ts: i64) {
        self.last_event_ts = ts;
    }

    /// Get the timestamp of the last received event.
    pub fn last_event_ts(&self) -> i64 {
        self.last_event_ts
    }

    /// Generate a `DataQualityEvent` for the current state if there is an issue.
    pub fn make_gap_event(&self, ts: i64) -> DataQualityEvent {
        DataQualityEvent {
            ts,
            severity: if self.gap_count > 3 {
                DataQualitySeverity::Error
            } else {
                DataQualitySeverity::Warning
            },
            message: format!(
                "Depth sequence gap detected (total gaps: {}). Requesting new snapshot.",
                self.gap_count
            ),
        }
    }

    /// Generate a successful sync event.
    pub fn make_sync_event(&self, ts: i64) -> DataQualityEvent {
        DataQualityEvent {
            ts,
            severity: DataQualitySeverity::Info,
            message: format!(
                "Book synchronized at update_id={}",
                self.last_update_id.unwrap_or(0)
            ),
        }
    }
}

impl Default for DataQualityState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_state_needs_resync() {
        let state = DataQualityState::new();
        assert!(state.needs_resync());
        assert!(!state.is_synced());
        assert_eq!(state.gap_count(), 0);
        assert_eq!(state.last_update_id(), None);
    }

    #[test]
    fn after_snapshot_is_synced() {
        let mut state = DataQualityState::new();
        state.on_snapshot(100);
        assert!(state.is_synced());
        assert!(!state.needs_resync());
        assert_eq!(state.last_update_id(), Some(100));
    }

    #[test]
    fn sequential_updates_remain_synced() {
        let mut state = DataQualityState::new();
        state.on_snapshot(100);

        // Update with first_id=101, final_id=105 — valid (no gap).
        assert!(state.check_depth_update(101, 105));
        assert!(state.is_synced());
        assert_eq!(state.last_update_id(), Some(105));

        // Next: first_id=106, final_id=110 — valid.
        assert!(state.check_depth_update(106, 110));
        assert!(state.is_synced());
        assert_eq!(state.last_update_id(), Some(110));
    }

    #[test]
    fn overlapping_updates_accepted() {
        let mut state = DataQualityState::new();
        state.on_snapshot(100);

        // Overlapping: first_id=99, final_id=103 — valid (first_id <= last+1).
        assert!(state.check_depth_update(99, 103));
        assert!(state.is_synced());
        assert_eq!(state.last_update_id(), Some(103));
    }

    #[test]
    fn gap_detected() {
        let mut state = DataQualityState::new();
        state.on_snapshot(100);

        // Gap: first_id=105 but last was 100, expected <=101.
        assert!(!state.check_depth_update(105, 110));
        assert!(!state.is_synced());
        assert!(state.needs_resync());
        assert_eq!(state.gap_count(), 1);
        // last_update_id should NOT have been updated.
        assert_eq!(state.last_update_id(), Some(100));
    }

    #[test]
    fn multiple_gaps_increment_count() {
        let mut state = DataQualityState::new();
        state.on_snapshot(100);

        // First gap.
        assert!(!state.check_depth_update(200, 210));
        assert_eq!(state.gap_count(), 1);

        // Resync.
        state.on_snapshot(210);

        // Second gap.
        assert!(!state.check_depth_update(300, 310));
        assert_eq!(state.gap_count(), 2);
    }

    #[test]
    fn first_update_without_snapshot_accepted() {
        let mut state = DataQualityState::new();
        // No snapshot yet, first update is accepted.
        assert!(state.check_depth_update(50, 55));
        assert_eq!(state.last_update_id(), Some(55));
        // Still not "synced" since on_snapshot was never called.
        assert!(!state.is_synced());
    }

    #[test]
    fn touch_updates_timestamp() {
        let mut state = DataQualityState::new();
        assert_eq!(state.last_event_ts(), 0);
        state.touch(1_700_000_000_000);
        assert_eq!(state.last_event_ts(), 1_700_000_000_000);
    }

    #[test]
    fn gap_event_severity_warning_for_few_gaps() {
        let mut state = DataQualityState::new();
        state.on_snapshot(100);
        state.check_depth_update(200, 210); // gap
        let event = state.make_gap_event(1_700_000_000_000);
        assert_eq!(event.severity, DataQualitySeverity::Warning);
        assert!(event.message.contains("1"));
    }

    #[test]
    fn gap_event_severity_error_for_many_gaps() {
        let mut state = DataQualityState::new();
        state.on_snapshot(100);
        // Create 4 gaps.
        for i in 0..4 {
            let base = 200 + i * 100;
            state.check_depth_update(base, base + 10);
            state.on_snapshot(base + 10);
        }
        let event = state.make_gap_event(1_700_000_000_000);
        assert_eq!(event.severity, DataQualitySeverity::Error);
    }

    #[test]
    fn sync_event_contains_update_id() {
        let mut state = DataQualityState::new();
        state.on_snapshot(42);
        let event = state.make_sync_event(1_700_000_000_000);
        assert_eq!(event.severity, DataQualitySeverity::Info);
        assert!(event.message.contains("42"));
    }

    #[test]
    fn default_is_same_as_new() {
        let a = DataQualityState::new();
        let b = DataQualityState::default();
        assert_eq!(a.is_synced(), b.is_synced());
        assert_eq!(a.gap_count(), b.gap_count());
        assert_eq!(a.last_update_id(), b.last_update_id());
    }
}
