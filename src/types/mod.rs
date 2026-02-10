pub mod events;
pub mod instrument;
pub mod ohlc;
pub mod side;

// Re-export commonly used types at the module level.
// These types are consumed by later phases (ingest, engine, UI).
#[allow(unused_imports)]
pub use events::{
    Bar, BarType, BookDelta, BookSnapshot, DataQualityEvent, DataQualitySeverity, MarketEvent,
    Trade,
};
#[allow(unused_imports)]
pub use instrument::InstrumentProfile;
#[allow(unused_imports)]
pub use ohlc::Ohlc;
#[allow(unused_imports)]
pub use side::Side;
