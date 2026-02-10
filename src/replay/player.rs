#![allow(dead_code)]

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use anyhow::{Context, Result};

use crate::types::MarketEvent;

use super::format::ReplayHeader;

/// Playback speed multiplier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaybackSpeed {
    Realtime, // 1x
    Fast2x,   // 2x
    Fast10x,  // 10x
    MaxSpeed, // no delay
}

impl PlaybackSpeed {
    pub fn multiplier(&self) -> f64 {
        match self {
            Self::Realtime => 1.0,
            Self::Fast2x => 2.0,
            Self::Fast10x => 10.0,
            Self::MaxSpeed => f64::INFINITY,
        }
    }
}

impl std::fmt::Display for PlaybackSpeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Realtime => write!(f, "1x"),
            Self::Fast2x => write!(f, "2x"),
            Self::Fast10x => write!(f, "10x"),
            Self::MaxSpeed => write!(f, "MAX"),
        }
    }
}

/// Replay player state.
pub enum PlayerState {
    Stopped,
    Playing,
    Paused,
}

/// Reads a replay file and yields events.
pub struct ReplayPlayer {
    header: ReplayHeader,
    events: Vec<MarketEvent>,
    position: usize,
    pub speed: PlaybackSpeed,
    pub state: PlayerState,
}

impl ReplayPlayer {
    /// Load a replay file from disk.
    pub fn load(path: &Path) -> Result<Self> {
        let file = File::open(path).context("Failed to open replay file")?;
        let reader = BufReader::new(file);
        let mut lines = reader.lines();

        // First line is the header
        let header_line = lines
            .next()
            .context("Empty replay file")?
            .context("Failed to read header")?;
        let header: ReplayHeader =
            serde_json::from_str(&header_line).context("Failed to parse replay header")?;

        // Remaining lines are events
        let mut events = Vec::new();
        for (i, line) in lines.enumerate() {
            let line = line.context("Failed to read event line")?;
            if line.trim().is_empty() {
                continue;
            }
            let event: MarketEvent = serde_json::from_str(&line)
                .with_context(|| format!("Failed to parse event at line {}", i + 2))?;
            events.push(event);
        }

        Ok(Self {
            header,
            events,
            position: 0,
            speed: PlaybackSpeed::Realtime,
            state: PlayerState::Stopped,
        })
    }

    pub fn header(&self) -> &ReplayHeader {
        &self.header
    }

    pub fn total_events(&self) -> usize {
        self.events.len()
    }

    pub fn current_position(&self) -> usize {
        self.position
    }

    pub fn progress(&self) -> f64 {
        if self.events.is_empty() {
            return 0.0;
        }
        self.position as f64 / self.events.len() as f64
    }

    /// Get the next event without advancing (peek).
    pub fn peek(&self) -> Option<&MarketEvent> {
        self.events.get(self.position)
    }

    /// Advance to the next event and return it.
    pub fn next_event(&mut self) -> Option<&MarketEvent> {
        if self.position >= self.events.len() {
            return None;
        }
        let event = &self.events[self.position];
        self.position += 1;
        Some(event)
    }

    /// Get the delay in milliseconds to the next event (for paced playback).
    pub fn delay_to_next_ms(&self) -> Option<i64> {
        if self.position == 0 || self.position >= self.events.len() {
            return Some(0);
        }

        let current_ts = event_ts(&self.events[self.position - 1]);
        let next_ts = event_ts(&self.events[self.position]);
        let delta = (next_ts - current_ts).max(0);

        let adjusted = match self.speed {
            PlaybackSpeed::MaxSpeed => 0,
            other => (delta as f64 / other.multiplier()) as i64,
        };

        Some(adjusted)
    }

    /// Reset to beginning.
    pub fn reset(&mut self) {
        self.position = 0;
        self.state = PlayerState::Stopped;
    }

    /// Seek to a specific position (0-based event index).
    pub fn seek(&mut self, position: usize) {
        self.position = position.min(self.events.len());
    }

    pub fn play(&mut self) {
        self.state = PlayerState::Playing;
    }

    pub fn pause(&mut self) {
        self.state = PlayerState::Paused;
    }

    pub fn stop(&mut self) {
        self.state = PlayerState::Stopped;
        self.position = 0;
    }

    pub fn is_finished(&self) -> bool {
        self.position >= self.events.len()
    }
}

fn event_ts(event: &MarketEvent) -> i64 {
    match event {
        MarketEvent::Trade(t) => t.ts,
        MarketEvent::BookSnapshot(s) => s.ts,
        MarketEvent::BookDelta(d) => d.ts,
        MarketEvent::DataQuality(q) => q.ts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::recorder::Recorder;
    use crate::types::{InstrumentProfile, Side, Trade};

    #[test]
    fn record_then_replay() {
        let dir = std::env::temp_dir().join("midas_test_player");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_replay.midas-replay");

        // Record
        let instrument = InstrumentProfile::default();
        let mut recorder = Recorder::new(&path, &instrument, 1_700_000_000_000).unwrap();

        for i in 0..5 {
            let event = MarketEvent::Trade(Trade {
                ts: 1_700_000_000_000 + i * 100,
                price: 42_500.0 + i as f64,
                qty: 0.1,
                side: if i % 2 == 0 { Side::Bid } else { Side::Ask },
            });
            recorder.record(&event).unwrap();
        }
        recorder.finish().unwrap();

        // Replay
        let mut player = ReplayPlayer::load(&path).unwrap();
        assert_eq!(player.total_events(), 5);
        assert_eq!(player.header().symbol, "BTCUSDT");

        player.play();
        let mut count = 0;
        while player.next_event().is_some() {
            count += 1;
        }
        assert_eq!(count, 5);
        assert!(player.is_finished());

        // Reset and replay
        player.reset();
        assert_eq!(player.current_position(), 0);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn playback_speed_display() {
        assert_eq!(format!("{}", PlaybackSpeed::Realtime), "1x");
        assert_eq!(format!("{}", PlaybackSpeed::Fast10x), "10x");
        assert_eq!(format!("{}", PlaybackSpeed::MaxSpeed), "MAX");
    }
}
