#![allow(dead_code)]

pub mod binance;
pub mod data_quality;
pub mod ingest_thread;

// Re-export key types for external consumers.
#[allow(unused_imports)]
pub use data_quality::DataQualityState;
#[allow(unused_imports)]
pub use ingest_thread::{IngestHandle, spawn_ingest_thread};
