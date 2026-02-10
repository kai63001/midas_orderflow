#![allow(dead_code)]

use serde::{Deserialize, Serialize};

use crate::types::InstrumentProfile;

/// Header for a replay file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayHeader {
    /// Format version.
    pub version: u32,
    /// Symbol that was recorded.
    pub symbol: String,
    /// Instrument profile at time of recording.
    pub instrument: InstrumentProfile,
    /// Timestamp of the first event.
    pub start_ts: i64,
    /// Timestamp of the last event (set on close).
    pub end_ts: i64,
    /// Total number of events.
    pub event_count: u64,
}

impl ReplayHeader {
    pub fn new(instrument: &InstrumentProfile, start_ts: i64) -> Self {
        Self {
            version: 1,
            symbol: instrument.symbol.clone(),
            instrument: instrument.clone(),
            start_ts,
            end_ts: 0,
            event_count: 0,
        }
    }
}

/// File format: first line is JSON header, subsequent lines are JSON MarketEvents.
/// ```text
/// {"version":1,"symbol":"BTCUSDT","instrument":{...},"start_ts":...,"end_ts":...,"event_count":...}
/// {"Trade":{"ts":...,"price":...,"qty":...,"side":"Bid"}}
/// {"BookDelta":{"ts":...,"side":"Ask","price":...,"qty":...}}
/// ...
/// ```
pub const FILE_EXTENSION: &str = "midas-replay";
