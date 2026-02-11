#![allow(dead_code)]

use eframe::egui::Color32;
use serde::{Deserialize, Serialize};

/// Color scheme for heatmap rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeatmapColorScheme {
    /// Blue → Cyan → Green → Yellow → Orange → Red
    CoolHot,
    /// Transparent → Dark Orange → Bright Orange (CodeRabbit style)
    Mono,
    /// Green → Yellow → Red
    Traffic,
}

impl Default for HeatmapColorScheme {
    fn default() -> Self {
        Self::CoolHot
    }
}

/// Map a 0.0–1.0 intensity to a Color32 through the selected gradient.
pub fn heatmap_color(intensity: f64, scheme: HeatmapColorScheme, opacity: f32) -> Color32 {
    let t = intensity.clamp(0.0, 1.0) as f32;

    if t < 0.01 {
        return Color32::TRANSPARENT;
    }

    let (r, g, b) = match scheme {
        HeatmapColorScheme::CoolHot => cool_hot_gradient(t),
        HeatmapColorScheme::Mono => mono_gradient(t),
        HeatmapColorScheme::Traffic => traffic_gradient(t),
    };

    let alpha = (t * opacity * 255.0).clamp(0.0, 255.0) as u8;
    Color32::from_rgba_premultiplied(
        (r * alpha as f32 / 255.0) as u8,
        (g * alpha as f32 / 255.0) as u8,
        (b * alpha as f32 / 255.0) as u8,
        alpha,
    )
}

/// Cool-to-Hot: blue → cyan → green → yellow → orange → red
fn cool_hot_gradient(t: f32) -> (f32, f32, f32) {
    if t < 0.2 {
        let s = t / 0.2;
        lerp3((0.0, 0.0, 80.0), (0.0, 100.0, 200.0), s)
    } else if t < 0.4 {
        let s = (t - 0.2) / 0.2;
        lerp3((0.0, 100.0, 200.0), (0.0, 200.0, 100.0), s)
    } else if t < 0.6 {
        let s = (t - 0.4) / 0.2;
        lerp3((0.0, 200.0, 100.0), (220.0, 220.0, 0.0), s)
    } else if t < 0.8 {
        let s = (t - 0.6) / 0.2;
        lerp3((220.0, 220.0, 0.0), (240.0, 140.0, 0.0), s)
    } else {
        let s = (t - 0.8) / 0.2;
        lerp3((240.0, 140.0, 0.0), (255.0, 50.0, 20.0), s)
    }
}

/// Mono orange: dark orange → bright orange (CodeRabbit style)
fn mono_gradient(t: f32) -> (f32, f32, f32) {
    if t < 0.5 {
        let s = t / 0.5;
        lerp3((40.0, 20.0, 0.0), (180.0, 90.0, 10.0), s)
    } else {
        let s = (t - 0.5) / 0.5;
        lerp3((180.0, 90.0, 10.0), (255.0, 165.0, 40.0), s)
    }
}

/// Traffic light: green → yellow → red
fn traffic_gradient(t: f32) -> (f32, f32, f32) {
    if t < 0.5 {
        let s = t / 0.5;
        lerp3((0.0, 150.0, 50.0), (220.0, 220.0, 0.0), s)
    } else {
        let s = (t - 0.5) / 0.5;
        lerp3((220.0, 220.0, 0.0), (220.0, 40.0, 20.0), s)
    }
}

#[inline]
fn lerp3(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) {
    (
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
    )
}

/// Sweep highlight color (orange accent).
pub fn sweep_color() -> Color32 {
    Color32::from_rgba_premultiplied(240, 140, 20, 200)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_intensity_is_transparent() {
        let c = heatmap_color(0.0, HeatmapColorScheme::CoolHot, 1.0);
        assert_eq!(c, Color32::TRANSPARENT);
    }

    #[test]
    fn full_intensity_is_opaque() {
        let c = heatmap_color(1.0, HeatmapColorScheme::CoolHot, 1.0);
        assert_ne!(c.a(), 0);
    }

    #[test]
    fn mono_gradient_works() {
        let c = heatmap_color(0.5, HeatmapColorScheme::Mono, 0.8);
        assert_ne!(c, Color32::TRANSPARENT);
    }
}
