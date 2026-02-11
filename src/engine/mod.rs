#![allow(dead_code)]

pub mod bar_builder;
pub mod compute_thread;
pub mod cvd;
pub mod footprint;
pub mod heatmap;
pub mod liquidity_map;
pub mod order_book;
pub mod signal_manager;
pub mod snapshot;
pub mod tape;
pub mod volume_profile;
pub mod vwap;

// Re-export key types for external consumers.
pub use compute_thread::spawn_compute_thread;
#[allow(unused_imports)]
pub use snapshot::{BookTop, ComputeSnapshot, DataQualityStatus, HeatmapSnapshotTile};
