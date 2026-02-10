#![allow(dead_code)]

use eframe::egui;

use crate::engine::footprint::FootprintBar;
use crate::types::Bar;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Viewport controller for a single chart pane (time + price axes).
///
/// Each pane (candle, footprint, CVD) gets its own `ChartState` for
/// independent pan/zoom. Crosshair sync is handled externally.
pub struct ChartState {
    /// Left edge of the visible viewport (timestamp in ms).
    pub visible_start_ts: i64,
    /// Right edge of the visible viewport (timestamp in ms).
    pub visible_end_ts: i64,
    /// Bottom of the price axis.
    pub price_low: f64,
    /// Top of the price axis.
    pub price_high: f64,
    /// When true, price axis auto-fits to visible bar range on each frame.
    pub auto_scale_price: bool,
    /// When true, the viewport right edge follows live data.
    pub auto_follow: bool,
    /// Current crosshair position (time, price) if hovering.
    pub crosshair_pos: Option<(i64, f64)>,
    /// True while the user is dragging (pan) inside any chart pane.
    pub is_dragging: bool,
}

impl Default for ChartState {
    fn default() -> Self {
        let now = now_ms();
        Self {
            visible_start_ts: now - 30 * 60 * 1000, // 30 minute window
            visible_end_ts: now,
            price_low: 90_000.0,
            price_high: 100_000.0,
            auto_scale_price: true,
            auto_follow: true,
            crosshair_pos: None,
            is_dragging: false,
        }
    }
}

impl ChartState {
    /// Duration of the visible window in milliseconds.
    #[inline]
    pub fn visible_duration(&self) -> i64 {
        self.visible_end_ts - self.visible_start_ts
    }

    /// Update the viewport to follow live data. Call once per frame.
    /// Keeps the same window duration but shifts the right edge to now.
    pub fn follow_live(&mut self) {
        if !self.auto_follow {
            return;
        }
        let now = now_ms();
        let duration = self.visible_duration();
        self.visible_end_ts = now;
        self.visible_start_ts = now - duration;
    }

    /// Zoom by `factor` (>1 zooms in, <1 zooms out) centered on `center_ts`.
    pub fn zoom(&mut self, factor: f64, center_ts: i64) {
        let duration = self.visible_duration() as f64;
        let new_duration = (duration / factor).max(1000.0); // min 1s window

        // Fraction of the window to the left of the center.
        let ratio = if duration > 0.0 {
            ((center_ts - self.visible_start_ts) as f64 / duration).clamp(0.0, 1.0)
        } else {
            0.5
        };

        self.visible_start_ts = center_ts - (new_duration * ratio) as i64;
        self.visible_end_ts = center_ts + (new_duration * (1.0 - ratio)) as i64;
    }

    /// Pan the viewport by `delta_ts` milliseconds (positive = shift right / forward).
    pub fn pan(&mut self, delta_ts: i64) {
        self.visible_start_ts += delta_ts;
        self.visible_end_ts += delta_ts;
        // User panned manually — disable auto-follow until they re-enable it.
        self.auto_follow = false;
    }

    /// Auto-fit the price axis to encompass all bars visible in the current time
    /// window, with a configurable `padding_pct` (e.g. 0.05 for 5% headroom).
    pub fn auto_fit_price(&mut self, bars: &[Bar]) {
        let padding_pct = 0.03;

        let mut low = f64::MAX;
        let mut high = f64::MIN;
        let mut found = false;

        for bar in bars {
            // Only consider bars that overlap the visible window.
            if bar.end_ts < self.visible_start_ts || bar.start_ts > self.visible_end_ts {
                continue;
            }
            low = low.min(bar.ohlc.low);
            high = high.max(bar.ohlc.high);
            found = true;
        }

        if found {
            let range = (high - low).max(0.1);
            let pad = range * padding_pct;
            self.price_low = low - pad;
            self.price_high = high + pad;
        }
    }

    /// Auto-fit the price axis to footprint bar level ranges.
    pub fn auto_fit_footprint(&mut self, bars: &[FootprintBar]) {
        let padding_pct = 0.03;
        let mut low = f64::MAX;
        let mut high = f64::MIN;
        let mut found = false;

        for bar in bars {
            if bar.end_ts < self.visible_start_ts || bar.start_ts > self.visible_end_ts {
                continue;
            }
            for &tick in bar.levels.keys() {
                let price = tick as f64 * bar.cluster_size;
                low = low.min(price - bar.cluster_size * 0.5);
                high = high.max(price + bar.cluster_size * 0.5);
                found = true;
            }
        }

        if found {
            let range = (high - low).max(0.1);
            let pad = range * padding_pct;
            self.price_low = low - pad;
            self.price_high = high + pad;
        }
    }

    /// Update price range from recent trades when no bars exist yet.
    pub fn auto_fit_trades(&mut self, trades: &[crate::types::Trade]) {
        if trades.is_empty() {
            return;
        }
        let mut low = f64::MAX;
        let mut high = f64::MIN;
        for trade in trades {
            low = low.min(trade.price);
            high = high.max(trade.price);
        }
        let range = (high - low).max(1.0);
        let pad = range * 0.1;
        self.price_low = low - pad;
        self.price_high = high + pad;
    }

    /// Zoom the price axis by `factor` centered on `center_price`.
    /// factor > 1 zooms in (narrows range), < 1 zooms out (widens range).
    pub fn zoom_price(&mut self, factor: f64, center_price: f64) {
        let range = self.price_high - self.price_low;
        let new_range = (range / factor).max(0.01);
        let ratio = if range > 0.0 {
            ((center_price - self.price_low) / range).clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.price_low = center_price - new_range * ratio;
        self.price_high = center_price + new_range * (1.0 - ratio);
        self.auto_scale_price = false;
    }

    // ---- Coordinate mapping --------------------------------------------------

    /// Map a timestamp to a screen X coordinate within `rect`.
    #[inline]
    pub fn ts_to_x(&self, ts: i64, rect: egui::Rect) -> f32 {
        let duration = self.visible_duration() as f64;
        if duration <= 0.0 {
            return rect.center().x;
        }
        let frac = (ts - self.visible_start_ts) as f64 / duration;
        rect.left() + frac as f32 * rect.width()
    }

    /// Map a screen X coordinate back to a timestamp.
    #[inline]
    pub fn x_to_ts(&self, x: f32, rect: egui::Rect) -> i64 {
        let frac = ((x - rect.left()) / rect.width()) as f64;
        self.visible_start_ts + (frac * self.visible_duration() as f64) as i64
    }

    /// Map a price to a screen Y coordinate within `rect` (higher price = lower Y).
    #[inline]
    pub fn price_to_y(&self, price: f64, rect: egui::Rect) -> f32 {
        let range = self.price_high - self.price_low;
        if range <= 0.0 {
            return rect.center().y;
        }
        let frac = (price - self.price_low) / range;
        // Invert: high price at top of rect (low Y value).
        rect.bottom() - frac as f32 * rect.height()
    }

    /// Map a screen Y coordinate back to a price.
    #[inline]
    pub fn y_to_price(&self, y: f32, rect: egui::Rect) -> f64 {
        let frac = ((rect.bottom() - y) / rect.height()) as f64;
        self.price_low + frac * (self.price_high - self.price_low)
    }
}
