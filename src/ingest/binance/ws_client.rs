#![allow(dead_code)]

//! Binance Futures WebSocket connection manager.
//!
//! Connects to `wss://fstream.binance.com/ws/{symbol}@aggTrade/{symbol}@depth@100ms`
//! and yields raw text messages. Handles reconnection with exponential backoff.

use std::time::Duration;

use anyhow::{Context, Result};
use futures_util::{SinkExt, StreamExt};
use tokio::time::sleep;
use tokio_tungstenite::{connect_async, tungstenite::Message};

/// Base URL for Binance Futures WebSocket API.
const BINANCE_FSTREAM_WS: &str = "wss://fstream.binance.com/ws";

/// Base URL for Binance Futures REST API (depth snapshots).
pub const BINANCE_FAPI_REST: &str = "https://fapi.binance.com";

/// Maximum reconnection backoff duration.
const MAX_BACKOFF: Duration = Duration::from_secs(30);

/// Initial reconnection backoff duration.
const INITIAL_BACKOFF: Duration = Duration::from_millis(500);

/// Backoff multiplier per retry.
const BACKOFF_MULTIPLIER: f64 = 2.0;

/// WebSocket client for Binance Futures streams.
pub struct BinanceWsClient {
    /// Symbol in lowercase (e.g., "btcusdt").
    symbol_lower: String,
    /// Current reconnection backoff duration.
    current_backoff: Duration,
}

impl BinanceWsClient {
    /// Create a new client for the given symbol.
    ///
    /// The symbol is normalized to lowercase internally.
    pub fn new(symbol: &str) -> Self {
        Self {
            symbol_lower: symbol.to_lowercase(),
            current_backoff: INITIAL_BACKOFF,
        }
    }

    /// Build the combined stream URL for aggTrade + depth streams.
    fn stream_url(&self) -> String {
        format!(
            "{}/{}@aggTrade/{}@depth@100ms",
            BINANCE_FSTREAM_WS, self.symbol_lower, self.symbol_lower
        )
    }

    /// Build the REST URL for fetching a depth snapshot.
    pub fn depth_snapshot_url(&self, limit: u32) -> String {
        format!(
            "{}/fapi/v1/depth?symbol={}&limit={}",
            BINANCE_FAPI_REST,
            self.symbol_lower.to_uppercase(),
            limit
        )
    }

    /// Connect to the combined WebSocket stream and process messages.
    ///
    /// Calls `on_message` for each text message received. If the connection
    /// drops, reconnects with exponential backoff.
    ///
    /// The `shutdown` future should resolve when the caller wants to stop.
    /// Typically this is a `tokio::sync::watch::Receiver` or similar.
    pub async fn connect_and_stream<F>(
        &mut self,
        mut on_message: F,
        shutdown: tokio::sync::watch::Receiver<bool>,
    ) -> Result<()>
    where
        F: FnMut(String) -> Result<()>,
    {
        loop {
            if *shutdown.borrow() {
                tracing::info!("WS client shutdown requested, exiting stream loop");
                return Ok(());
            }

            let url = self.stream_url();
            tracing::info!("Connecting to Binance WS: {}", url);

            match connect_async(&url).await {
                Ok((ws_stream, _response)) => {
                    tracing::info!("Connected to Binance WS stream");
                    // Reset backoff on successful connection.
                    self.current_backoff = INITIAL_BACKOFF;

                    let (mut write, mut read) = ws_stream.split();

                    loop {
                        if *shutdown.borrow() {
                            // Attempt graceful close.
                            let _ = write.send(Message::Close(None)).await;
                            tracing::info!("WS client shutdown, closing connection");
                            return Ok(());
                        }

                        // Use a timeout so we can periodically check shutdown.
                        let msg_future = tokio::time::timeout(Duration::from_secs(5), read.next());

                        match msg_future.await {
                            Ok(Some(Ok(Message::Text(text)))) => {
                                if let Err(e) = on_message(text.to_string()) {
                                    tracing::warn!("Error processing WS message: {:#}", e);
                                }
                            }
                            Ok(Some(Ok(Message::Ping(payload)))) => {
                                let _ = write.send(Message::Pong(payload)).await;
                            }
                            Ok(Some(Ok(Message::Close(_)))) => {
                                tracing::warn!("WS server sent close frame, will reconnect");
                                break;
                            }
                            Ok(Some(Ok(_))) => {
                                // Binary or other message type — ignore.
                            }
                            Ok(Some(Err(e))) => {
                                tracing::error!("WS read error: {:#}", e);
                                break;
                            }
                            Ok(None) => {
                                tracing::warn!("WS stream ended, will reconnect");
                                break;
                            }
                            Err(_) => {
                                // Timeout — just loop back to check shutdown.
                                continue;
                            }
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("Failed to connect to Binance WS: {:#}", e);
                }
            }

            // Reconnect with backoff.
            if *shutdown.borrow() {
                return Ok(());
            }

            tracing::info!("Reconnecting in {:?} (backoff)", self.current_backoff);
            sleep(self.current_backoff).await;
            self.current_backoff = Duration::from_secs_f64(
                (self.current_backoff.as_secs_f64() * BACKOFF_MULTIPLIER)
                    .min(MAX_BACKOFF.as_secs_f64()),
            );
        }
    }

    /// Fetch a depth snapshot from the REST API.
    pub async fn fetch_depth_snapshot(&self) -> Result<super::messages::BinanceDepthSnapshot> {
        let url = self.depth_snapshot_url(1000);
        tracing::info!("Fetching depth snapshot from: {}", url);

        let resp = reqwest::get(&url)
            .await
            .context("Failed to fetch depth snapshot")?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("Depth snapshot request failed: HTTP {} — {}", status, body);
        }

        let snapshot: super::messages::BinanceDepthSnapshot = resp
            .json()
            .await
            .context("Failed to parse depth snapshot JSON")?;

        tracing::info!(
            "Received depth snapshot: lastUpdateId={}, bids={}, asks={}",
            snapshot.last_update_id,
            snapshot.bids.len(),
            snapshot.asks.len()
        );

        Ok(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_url_format() {
        let client = BinanceWsClient::new("BTCUSDT");
        let url = client.stream_url();
        assert_eq!(
            url,
            "wss://fstream.binance.com/ws/btcusdt@aggTrade/btcusdt@depth@100ms"
        );
    }

    #[test]
    fn stream_url_already_lowercase() {
        let client = BinanceWsClient::new("ethusdt");
        let url = client.stream_url();
        assert_eq!(
            url,
            "wss://fstream.binance.com/ws/ethusdt@aggTrade/ethusdt@depth@100ms"
        );
    }

    #[test]
    fn depth_snapshot_url_format() {
        let client = BinanceWsClient::new("btcusdt");
        let url = client.depth_snapshot_url(1000);
        assert_eq!(
            url,
            "https://fapi.binance.com/fapi/v1/depth?symbol=BTCUSDT&limit=1000"
        );
    }

    #[test]
    fn depth_snapshot_url_custom_limit() {
        let client = BinanceWsClient::new("ETHUSDT");
        let url = client.depth_snapshot_url(500);
        assert_eq!(
            url,
            "https://fapi.binance.com/fapi/v1/depth?symbol=ETHUSDT&limit=500"
        );
    }

    #[test]
    fn initial_backoff() {
        let client = BinanceWsClient::new("BTCUSDT");
        assert_eq!(client.current_backoff, Duration::from_millis(500));
    }
}
