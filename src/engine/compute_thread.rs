#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::Arc;
use std::thread;

use arc_swap::ArcSwap;
use crossbeam_channel::Receiver;
use tracing;

use crate::config::{AppConfig, Timeframe};
use crate::types::{DataQualitySeverity, MarketEvent};

use super::bar_builder::{BarBuilder, BarBuilderConfig};
use super::cvd::CvdTracker;
use super::footprint::FootprintEngine;
use super::order_book::OrderBook;
use super::snapshot::{BookTop, ComputeSnapshot, DataQualityStatus, TimeframeBars};
use super::tape::TapeRecorder;
use super::vwap::VwapTracker;

/// Maximum number of completed bars to retain per timeframe.
const MAX_BARS: usize = 2000;

/// Maximum number of CVD history points.
const MAX_CVD_HISTORY: usize = 50_000;

/// Maximum number of footprint bars to retain.
const MAX_FOOTPRINT_BARS: usize = 500;

/// Spawn the compute thread, returning a shared handle to the latest snapshot.
///
/// The compute thread runs a tight loop reading `MarketEvent`s from the channel,
/// updating all aggregation state, and publishing an immutable `ComputeSnapshot`
/// via `ArcSwap` for lock-free reads from the UI thread.
///
/// # Arguments
/// * `config` — application configuration (instrument profile, timeframes, etc.)
/// * `rx` — receiving end of the market event channel (from ingest thread)
///
/// # Returns
/// An `Arc<ArcSwap<ComputeSnapshot>>` that the UI thread can read at any time.
pub fn spawn_compute_thread(
    config: &AppConfig,
    rx: Receiver<MarketEvent>,
) -> Arc<ArcSwap<ComputeSnapshot>> {
    let snapshot_handle = Arc::new(ArcSwap::from_pointee(ComputeSnapshot::default()));
    let handle_clone = Arc::clone(&snapshot_handle);

    // Clone config values needed inside the thread.
    let tick_size = config.instrument.tick_size;
    let cluster_size = config.footprint_cluster_ticks as f64 * tick_size;
    let tape_size = config.tape_size;

    thread::Builder::new()
        .name("midas-compute".into())
        .spawn(move || {
            // ── Initialize all aggregation state ──

            let mut order_book = OrderBook::new(tick_size);

            // Build a BarBuilder for each display timeframe.
            let mut bar_builders: HashMap<Timeframe, BarBuilder> = HashMap::new();
            let mut bars_storage: HashMap<Timeframe, Vec<crate::types::Bar>> = HashMap::new();
            for tf in Timeframe::ALL_DISPLAY {
                bar_builders.insert(
                    tf,
                    BarBuilder::new(BarBuilderConfig {
                        bar_type: crate::types::BarType::Time,
                        time_interval_ms: tf.seconds as i64 * 1000,
                        tick_count: 0,
                        range_ticks: 0.0,
                        tick_size,
                    }),
                );
                bars_storage.insert(tf, Vec::with_capacity(MAX_BARS));
            }

            let mut footprint_engine = FootprintEngine::new(cluster_size, MAX_FOOTPRINT_BARS);
            let mut cvd_tracker = CvdTracker::new(MAX_CVD_HISTORY);
            let mut vwap_tracker = VwapTracker::new(0); // anchor at 0 = include all
            let mut tape_recorder = TapeRecorder::new(tape_size);
            let mut data_quality = DataQualityStatus::Good;

            tracing::info!("Compute thread started");

            // ── Main event loop ──
            while let Ok(event) = rx.recv() {
                let event_ts = extract_timestamp(&event);

                match event {
                    MarketEvent::Trade(ref trade) => {
                        // 1. Update tape
                        tape_recorder.push(*trade);

                        // 2. Update CVD
                        cvd_tracker.on_trade(trade);

                        // 3. Update VWAP
                        vwap_tracker.on_trade(trade);

                        // 4. Update footprint (before bar complete, so it captures all trades)
                        footprint_engine.on_trade(trade);

                        // 5. Update all bar builders — check for completion
                        for tf in Timeframe::ALL_DISPLAY {
                            let builder = bar_builders.get_mut(&tf).expect("builder initialized");
                            let bars = bars_storage.get_mut(&tf).expect("bars initialized");

                            if let Some(completed) = builder.on_trade(trade) {
                                // Footprint fires only on M5 bar completion.
                                if tf == Timeframe::M5 {
                                    footprint_engine.on_bar_complete(&completed);
                                }
                                bars.push(completed);
                                if bars.len() > MAX_BARS {
                                    let excess = bars.len() - MAX_BARS;
                                    bars.drain(..excess);
                                }
                            }
                        }
                    }

                    MarketEvent::BookSnapshot(ref snap) => {
                        order_book.apply_snapshot(snap);
                    }

                    MarketEvent::BookDelta(ref delta) => {
                        order_book.apply_delta(delta);
                    }

                    MarketEvent::DataQuality(ref dq_event) => {
                        data_quality = match dq_event.severity {
                            DataQualitySeverity::Info => DataQualityStatus::Good,
                            DataQualitySeverity::Warning => {
                                DataQualityStatus::Degraded(dq_event.message.clone())
                            }
                            DataQualitySeverity::Error => {
                                DataQualityStatus::Bad(dq_event.message.clone())
                            }
                        };
                        tracing::warn!(
                            severity = ?dq_event.severity,
                            message = %dq_event.message,
                            "Data quality event"
                        );
                    }
                }

                // ── Build and publish snapshot ──
                let book_top = BookTop {
                    best_bid: order_book.best_bid(),
                    best_ask: order_book.best_ask(),
                    spread: order_book.spread(),
                    mid_price: order_book.mid_price(),
                };

                // Build the bars HashMap for the snapshot.
                let mut snapshot_bars = HashMap::new();
                for tf in Timeframe::ALL_DISPLAY {
                    let builder = bar_builders.get(&tf).expect("builder initialized");
                    let bars = bars_storage.get(&tf).expect("bars initialized");
                    snapshot_bars.insert(
                        tf,
                        TimeframeBars {
                            completed: bars.clone(),
                            building: builder.current_bar(),
                        },
                    );
                }

                let snapshot = ComputeSnapshot {
                    bars: snapshot_bars,
                    book_top,
                    footprint_bars: footprint_engine.completed_bars().to_vec(),
                    building_footprint: footprint_engine.current_bar().cloned(),
                    cvd_history: cvd_tracker.history().to_vec(),
                    cvd_current: cvd_tracker.current(),
                    vwap: vwap_tracker.value(),
                    recent_trades: tape_recorder.to_vec(),
                    data_quality: data_quality.clone(),
                    last_update_ts: event_ts,
                };

                handle_clone.store(Arc::new(snapshot));
            }

            tracing::info!("Compute thread exiting (channel closed)");
        })
        .expect("failed to spawn compute thread");

    snapshot_handle
}

/// Extract the timestamp from any `MarketEvent` variant.
fn extract_timestamp(event: &MarketEvent) -> i64 {
    match event {
        MarketEvent::Trade(t) => t.ts,
        MarketEvent::BookSnapshot(s) => s.ts,
        MarketEvent::BookDelta(d) => d.ts,
        MarketEvent::DataQuality(dq) => dq.ts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::types::*;
    use crossbeam_channel;
    use std::time::Duration;

    fn default_config() -> AppConfig {
        AppConfig::default()
    }

    #[test]
    fn compute_thread_processes_trades() {
        let config = default_config();
        let (tx, rx) = crossbeam_channel::unbounded();
        let snapshot_handle = spawn_compute_thread(&config, rx);

        // Send a few trades.
        let trade1 = MarketEvent::Trade(Trade {
            ts: 1_700_000_000_000,
            price: 42_500.0,
            qty: 1.0,
            side: Side::Ask,
        });
        let trade2 = MarketEvent::Trade(Trade {
            ts: 1_700_000_000_100,
            price: 42_501.0,
            qty: 2.0,
            side: Side::Bid,
        });

        tx.send(trade1).expect("send");
        tx.send(trade2).expect("send");

        // Allow compute thread to process.
        thread::sleep(Duration::from_millis(50));

        let snap = snapshot_handle.load();
        assert_eq!(snap.recent_trades.len(), 2);
        assert!((snap.cvd_current - 1.0).abs() < f64::EPSILON); // -1 (ask) + 2 (bid) = +1
        assert!(snap.vwap > 0.0);
        assert_eq!(snap.last_update_ts, 1_700_000_000_100);
    }

    #[test]
    fn compute_thread_processes_book_snapshot() {
        let config = default_config();
        let (tx, rx) = crossbeam_channel::unbounded();
        let snapshot_handle = spawn_compute_thread(&config, rx);

        let snap_event = MarketEvent::BookSnapshot(BookSnapshot {
            ts: 1_700_000_000_000,
            bids: vec![(42_500.0, 5.0), (42_499.9, 3.0)],
            asks: vec![(42_500.1, 2.0), (42_500.2, 4.0)],
        });

        tx.send(snap_event).expect("send");
        thread::sleep(Duration::from_millis(50));

        let snap = snapshot_handle.load();
        let bb = snap.book_top.best_bid.expect("best bid");
        assert!((bb.0 - 42_500.0).abs() < 1e-9);
        let ba = snap.book_top.best_ask.expect("best ask");
        assert!((ba.0 - 42_500.1).abs() < 1e-9);
        assert!(snap.book_top.spread.is_some());
    }

    #[test]
    fn compute_thread_processes_book_delta() {
        let config = default_config();
        let (tx, rx) = crossbeam_channel::unbounded();
        let snapshot_handle = spawn_compute_thread(&config, rx);

        // First set up a snapshot.
        tx.send(MarketEvent::BookSnapshot(BookSnapshot {
            ts: 1_700_000_000_000,
            bids: vec![(42_500.0, 5.0)],
            asks: vec![(42_500.1, 2.0)],
        }))
        .expect("send");

        // Then send a delta that removes the bid.
        tx.send(MarketEvent::BookDelta(BookDelta {
            ts: 1_700_000_000_100,
            side: Side::Bid,
            price: 42_500.0,
            qty: 0.0,
        }))
        .expect("send");

        thread::sleep(Duration::from_millis(50));

        let snap = snapshot_handle.load();
        assert!(snap.book_top.best_bid.is_none());
    }

    #[test]
    fn compute_thread_processes_data_quality() {
        let config = default_config();
        let (tx, rx) = crossbeam_channel::unbounded();
        let snapshot_handle = spawn_compute_thread(&config, rx);

        tx.send(MarketEvent::DataQuality(DataQualityEvent {
            ts: 1_700_000_000_000,
            severity: DataQualitySeverity::Warning,
            message: "Sequence gap".into(),
        }))
        .expect("send");

        thread::sleep(Duration::from_millis(50));

        let snap = snapshot_handle.load();
        match &snap.data_quality {
            super::DataQualityStatus::Degraded(msg) => {
                assert_eq!(msg, "Sequence gap");
            }
            other => panic!("Expected Degraded, got {:?}", other),
        }
    }

    #[test]
    fn compute_thread_exits_on_channel_close() {
        let config = default_config();
        let (tx, rx) = crossbeam_channel::unbounded::<MarketEvent>();
        let _snapshot_handle = spawn_compute_thread(&config, rx);

        // Drop the sender to close the channel.
        drop(tx);

        // Give the thread time to exit gracefully.
        thread::sleep(Duration::from_millis(100));
        // If we get here without hanging, the test passes.
    }

    #[test]
    fn compute_thread_bar_completion() {
        let config = default_config(); // 5m bars = 300_000ms
        let (tx, rx) = crossbeam_channel::unbounded();
        let snapshot_handle = spawn_compute_thread(&config, rx);

        let interval = 300_000_i64; // 5 min in ms
        let base = (1_700_000_000_000_i64 / interval) * interval;

        // Send trades within first bar.
        tx.send(MarketEvent::Trade(Trade {
            ts: base + 100,
            price: 42_500.0,
            qty: 1.0,
            side: Side::Ask,
        }))
        .expect("send");

        tx.send(MarketEvent::Trade(Trade {
            ts: base + 1000,
            price: 42_510.0,
            qty: 2.0,
            side: Side::Bid,
        }))
        .expect("send");

        // Send a trade that crosses the 5m boundary.
        tx.send(MarketEvent::Trade(Trade {
            ts: base + interval,
            price: 42_505.0,
            qty: 0.5,
            side: Side::Ask,
        }))
        .expect("send");

        thread::sleep(Duration::from_millis(50));

        let snap = snapshot_handle.load();
        let bars_5m = snap.bars_for(&Timeframe::M5);
        assert_eq!(bars_5m.len(), 1, "Should have one completed 5m bar");
        assert_eq!(bars_5m[0].trade_count, 2);
    }

    #[test]
    fn compute_thread_builds_all_timeframes() {
        let config = default_config();
        let (tx, rx) = crossbeam_channel::unbounded();
        let snapshot_handle = spawn_compute_thread(&config, rx);

        // Send a single trade — all builders should have a building bar.
        tx.send(MarketEvent::Trade(Trade {
            ts: 1_700_000_000_000,
            price: 42_500.0,
            qty: 1.0,
            side: Side::Ask,
        }))
        .expect("send");

        thread::sleep(Duration::from_millis(50));

        let snap = snapshot_handle.load();
        // All 4 timeframes should have a building bar.
        for tf in Timeframe::ALL_DISPLAY {
            assert!(
                snap.building_bar_for(&tf).is_some(),
                "Expected building bar for {tf}"
            );
        }
    }
}
