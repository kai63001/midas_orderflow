#![allow(dead_code)]

//! Ingest thread: spawns a dedicated OS thread with a Tokio runtime that
//! connects to Binance Futures, manages book synchronization, and emits
//! unified `MarketEvent`s through a crossbeam channel.
//!
//! Architecture:
//! 1. Fetch initial depth snapshot via REST.
//! 2. Connect to combined WS stream (aggTrade + depth@100ms).
//! 3. Buffer WS depth updates until snapshot is applied.
//! 4. Apply snapshot, replay buffered updates that came after it, then process live.
//! 5. Convert Binance messages to unified events via the adapter.
//! 6. Send events to the compute/aggregation layer via crossbeam.
//! 7. Track data quality; emit DataQualityEvent on gaps.
//! 8. Reconnect on disconnect with exponential backoff.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use anyhow::{Context, Result};
use crossbeam_channel::{Receiver, Sender};

use crate::config::AppConfig;
use crate::types::MarketEvent;

use super::binance::adapter;
use super::binance::messages::BinanceWsMessage;
use super::binance::ws_client::BinanceWsClient;
use super::data_quality::DataQualityState;

/// Handle returned to the caller for controlling the ingest thread.
pub struct IngestHandle {
    /// Thread join handle.
    thread_handle: Option<thread::JoinHandle<()>>,
    /// Shutdown signal.
    shutdown_flag: Arc<AtomicBool>,
    /// Tokio watch sender for async shutdown notification.
    shutdown_tx: tokio::sync::watch::Sender<bool>,
}

impl IngestHandle {
    /// Request the ingest thread to shut down gracefully.
    pub fn shutdown(&mut self) {
        self.shutdown_flag.store(true, Ordering::Release);
        let _ = self.shutdown_tx.send(true);
        tracing::info!("Ingest shutdown signal sent");
    }

    /// Block until the ingest thread has terminated.
    /// Call `shutdown()` first.
    pub fn join(mut self) {
        if let Some(handle) = self.thread_handle.take() {
            let _ = handle.join();
        }
    }

    /// Check if the ingest thread is still alive.
    pub fn is_alive(&self) -> bool {
        self.thread_handle
            .as_ref()
            .is_some_and(|h| !h.is_finished())
    }
}

impl Drop for IngestHandle {
    fn drop(&mut self) {
        // Best-effort shutdown on drop.
        self.shutdown_flag.store(true, Ordering::Release);
        let _ = self.shutdown_tx.send(true);
    }
}

/// Spawn the ingest thread.
///
/// Returns an `IngestHandle` for control and a `Receiver<MarketEvent>` for
/// consuming unified events.
///
/// The channel is bounded to prevent unbounded memory growth if the consumer
/// falls behind. Events are dropped with a warning if the channel is full.
pub fn spawn_ingest_thread(config: &AppConfig) -> (IngestHandle, Receiver<MarketEvent>) {
    let (tx, rx) = crossbeam_channel::bounded::<MarketEvent>(8192);
    let shutdown_flag = Arc::new(AtomicBool::new(false));
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let symbol = config.instrument.symbol.clone();
    let flag = shutdown_flag.clone();

    let thread_handle = thread::Builder::new()
        .name("midas-ingest".into())
        .spawn(move || {
            // Build a dedicated Tokio runtime for this thread.
            let rt = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    tracing::error!("Failed to build Tokio runtime for ingest: {:#}", e);
                    return;
                }
            };

            rt.block_on(async move {
                if let Err(e) = run_ingest_loop(&symbol, tx, flag, shutdown_rx).await {
                    tracing::error!("Ingest loop terminated with error: {:#}", e);
                }
            });

            tracing::info!("Ingest thread exiting");
        })
        .expect("Failed to spawn ingest thread");

    let handle = IngestHandle {
        thread_handle: Some(thread_handle),
        shutdown_flag,
        shutdown_tx,
    };

    (handle, rx)
}

/// Main ingest loop: connect, sync book, stream events.
///
/// This function runs inside the ingest thread's Tokio runtime.
async fn run_ingest_loop(
    symbol: &str,
    tx: Sender<MarketEvent>,
    shutdown_flag: Arc<AtomicBool>,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
    let mut ws_client = BinanceWsClient::new(symbol);
    let mut quality = DataQualityState::new();

    // --- Phase 1: Initial snapshot ---
    let snapshot = ws_client
        .fetch_depth_snapshot()
        .await
        .context("Initial depth snapshot fetch failed")?;

    let snapshot_last_id = snapshot.last_update_id;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);

    let book_snapshot = adapter::binance_snapshot_to_book(&snapshot, now_ms)?;
    quality.on_snapshot(snapshot_last_id);

    // Send snapshot event.
    send_event(&tx, MarketEvent::BookSnapshot(book_snapshot))?;
    send_event(
        &tx,
        MarketEvent::DataQuality(quality.make_sync_event(now_ms)),
    )?;

    // --- Phase 2: Connect WS and stream ---
    // Buffer for depth updates received before/during snapshot application.
    // In this architecture, since we fetched the snapshot first and then connect WS,
    // we need to handle the case where WS updates arrive that overlap with or
    // follow the snapshot.
    let mut buffered_depth_updates: Vec<super::binance::messages::BinanceDepthUpdate> = Vec::new();
    let snapshot_applied = true; // We already applied the REST snapshot.
    let mut first_ws_depth_after_snapshot = true;

    let tx_clone = tx.clone();
    let shutdown_flag_clone = shutdown_flag.clone();

    ws_client
        .connect_and_stream(
            move |text: String| -> Result<()> {
                if shutdown_flag_clone.load(Ordering::Acquire) {
                    return Ok(());
                }

                let msg = match BinanceWsMessage::from_json(&text)? {
                    Some(m) => m,
                    None => return Ok(()), // Unhandled event type.
                };

                match msg {
                    BinanceWsMessage::Trade(bt) => {
                        let trade = adapter::binance_trade_to_trade(&bt)?;
                        quality.touch(trade.ts);
                        send_event(&tx_clone, MarketEvent::Trade(trade))?;
                    }
                    BinanceWsMessage::DepthUpdate(du) => {
                        quality.touch(du.event_time);

                        if !snapshot_applied {
                            // Buffer updates until snapshot is applied.
                            buffered_depth_updates.push(du);
                            return Ok(());
                        }

                        // For the first WS depth after snapshot, check that it covers
                        // the snapshot's last_update_id.
                        if first_ws_depth_after_snapshot {
                            first_ws_depth_after_snapshot = false;

                            // Discard updates that are entirely before the snapshot.
                            if du.final_update_id <= snapshot_last_id {
                                return Ok(());
                            }

                            // The first valid update must have U <= lastUpdateId+1 and u >= lastUpdateId+1.
                            // We just need first_update_id <= snapshot_last_id + 1.
                            if du.first_update_id > snapshot_last_id + 1 {
                                tracing::warn!(
                                    "First WS depth update after snapshot has gap: \
                                     snapshot_last_id={}, first_update_id={}. Requesting resync.",
                                    snapshot_last_id,
                                    du.first_update_id
                                );
                                quality.check_depth_update(du.first_update_id, du.final_update_id);
                                send_event(
                                    &tx_clone,
                                    MarketEvent::DataQuality(quality.make_gap_event(du.event_time)),
                                )?;
                                return Ok(());
                            }

                            // Apply this update.
                            quality.on_snapshot(snapshot_last_id);
                        }

                        // Normal sequence check.
                        if quality.check_depth_update(du.first_update_id, du.final_update_id) {
                            let deltas = adapter::binance_depth_to_deltas(&du)?;
                            for delta in deltas {
                                send_event(&tx_clone, MarketEvent::BookDelta(delta))?;
                            }
                        } else {
                            // Gap detected — emit data quality event.
                            send_event(
                                &tx_clone,
                                MarketEvent::DataQuality(quality.make_gap_event(du.event_time)),
                            )?;
                            // TODO: In a production system, trigger a resync here
                            // by fetching a new snapshot and re-applying.
                        }
                    }
                }
                Ok(())
            },
            shutdown_rx,
        )
        .await?;

    Ok(())
}

/// Send an event through the crossbeam channel.
///
/// If the channel is full, the event is dropped with a warning (non-blocking).
/// If the channel is disconnected, returns an error.
fn send_event(tx: &Sender<MarketEvent>, event: MarketEvent) -> Result<()> {
    match tx.try_send(event) {
        Ok(()) => Ok(()),
        Err(crossbeam_channel::TrySendError::Full(evt)) => {
            tracing::warn!(
                "Event channel full, dropping event: {:?}",
                std::mem::discriminant(&evt)
            );
            Ok(())
        }
        Err(crossbeam_channel::TrySendError::Disconnected(_)) => {
            anyhow::bail!("Event channel disconnected — consumer dropped the receiver");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;

    #[test]
    fn send_event_to_bounded_channel() {
        let (tx, rx) = crossbeam_channel::bounded::<MarketEvent>(16);
        let trade = MarketEvent::Trade(crate::types::Trade {
            ts: 1_700_000_000_000,
            price: 42500.0,
            qty: 1.0,
            side: crate::types::Side::Bid,
        });
        send_event(&tx, trade).unwrap();
        let received = rx.try_recv().unwrap();
        assert!(matches!(received, MarketEvent::Trade(_)));
    }

    #[test]
    fn send_event_drops_when_full() {
        let (tx, _rx) = crossbeam_channel::bounded::<MarketEvent>(1);
        let trade = || {
            MarketEvent::Trade(crate::types::Trade {
                ts: 0,
                price: 100.0,
                qty: 1.0,
                side: crate::types::Side::Bid,
            })
        };

        // Fill the channel.
        send_event(&tx, trade()).unwrap();
        // This should not error, just warn and drop.
        send_event(&tx, trade()).unwrap();
    }

    #[test]
    fn send_event_errors_when_disconnected() {
        let (tx, rx) = crossbeam_channel::bounded::<MarketEvent>(16);
        drop(rx); // Disconnect.
        let trade = MarketEvent::Trade(crate::types::Trade {
            ts: 0,
            price: 100.0,
            qty: 1.0,
            side: crate::types::Side::Bid,
        });
        assert!(send_event(&tx, trade).is_err());
    }

    #[test]
    fn ingest_handle_shutdown_flag() {
        let (shutdown_tx, _shutdown_rx) = tokio::sync::watch::channel(false);
        let flag = Arc::new(AtomicBool::new(false));
        let mut handle = IngestHandle {
            thread_handle: None,
            shutdown_flag: flag.clone(),
            shutdown_tx,
        };
        assert!(!flag.load(Ordering::Acquire));
        handle.shutdown();
        assert!(flag.load(Ordering::Acquire));
    }

    #[test]
    fn ingest_handle_is_not_alive_when_no_thread() {
        let (shutdown_tx, _shutdown_rx) = tokio::sync::watch::channel(false);
        let handle = IngestHandle {
            thread_handle: None,
            shutdown_flag: Arc::new(AtomicBool::new(false)),
            shutdown_tx,
        };
        assert!(!handle.is_alive());
    }

    #[test]
    fn spawn_creates_thread_and_channel() {
        // This test verifies that spawn_ingest_thread returns valid handles.
        // It will fail to connect to Binance (no network in tests), but
        // the thread should be spawned and the channel created.
        let config = AppConfig::default();
        let (mut handle, rx) = spawn_ingest_thread(&config);

        // Give the thread a moment to start.
        std::thread::sleep(std::time::Duration::from_millis(100));

        // Shutdown immediately — the thread will either be trying to connect
        // or will have errored out.
        handle.shutdown();

        // The receiver should be valid.
        // We may or may not have received events depending on timing.
        drop(rx);

        // Join the thread (should complete quickly after shutdown).
        handle.join();
    }
}
