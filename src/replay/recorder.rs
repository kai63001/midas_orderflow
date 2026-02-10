#![allow(dead_code)]

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use anyhow::Result;

use crate::types::{InstrumentProfile, MarketEvent};

use super::format::ReplayHeader;

/// Records unified market events to disk in newline-delimited JSON format.
pub struct Recorder {
    writer: BufWriter<File>,
    header: ReplayHeader,
}

impl Recorder {
    /// Create a new recorder, writing to the given file path.
    pub fn new(path: &Path, instrument: &InstrumentProfile, start_ts: i64) -> Result<Self> {
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);

        let header = ReplayHeader::new(instrument, start_ts);
        // Write header as first line (will be rewritten on close)
        let header_json = serde_json::to_string(&header)?;
        writeln!(writer, "{}", header_json)?;

        Ok(Self { writer, header })
    }

    /// Record a single market event.
    pub fn record(&mut self, event: &MarketEvent) -> Result<()> {
        let json = serde_json::to_string(event)?;
        writeln!(self.writer, "{}", json)?;
        self.header.event_count += 1;

        // Update end timestamp
        let ts = match event {
            MarketEvent::Trade(t) => t.ts,
            MarketEvent::BookSnapshot(s) => s.ts,
            MarketEvent::BookDelta(d) => d.ts,
            MarketEvent::DataQuality(q) => q.ts,
        };
        self.header.end_ts = ts;

        Ok(())
    }

    /// Flush and finalize the recording.
    pub fn finish(mut self) -> Result<ReplayHeader> {
        self.writer.flush()?;
        Ok(self.header)
    }

    pub fn event_count(&self) -> u64 {
        self.header.event_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Side, Trade};
    use std::io::Read;

    #[test]
    fn record_and_read_back() {
        let dir = std::env::temp_dir().join("midas_test_recorder");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.midas-replay");

        let instrument = InstrumentProfile::default();
        let mut recorder = Recorder::new(&path, &instrument, 1_700_000_000_000).unwrap();

        let trade = MarketEvent::Trade(Trade {
            ts: 1_700_000_000_100,
            price: 42_500.0,
            qty: 0.5,
            side: Side::Bid,
        });
        recorder.record(&trade).unwrap();
        recorder.record(&trade).unwrap();

        let header = recorder.finish().unwrap();
        assert_eq!(header.event_count, 2);
        assert_eq!(header.end_ts, 1_700_000_000_100);

        // Read back
        let mut contents = String::new();
        File::open(&path)
            .unwrap()
            .read_to_string(&mut contents)
            .unwrap();
        let lines: Vec<&str> = contents.lines().collect();
        assert_eq!(lines.len(), 3); // header + 2 events

        // Parse header
        let parsed_header: ReplayHeader = serde_json::from_str(lines[0]).unwrap();
        assert_eq!(parsed_header.symbol, "BTCUSDT");

        // Parse event
        let parsed_event: MarketEvent = serde_json::from_str(lines[1]).unwrap();
        assert!(matches!(parsed_event, MarketEvent::Trade(_)));

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
