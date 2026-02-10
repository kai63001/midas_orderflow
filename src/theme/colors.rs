#![allow(dead_code)]

use eframe::egui::Color32;

// CodeRabbit-style modern retro color palette.
// Dark, clean, mono-technical with orange accents.

// --- Backgrounds ---
/// Deep charcoal (near-black, slightly warm) — main background.
pub const BG_BASE: Color32 = Color32::from_rgb(22, 22, 26);
/// Slightly lighter charcoal — panel background.
pub const BG_PANEL: Color32 = Color32::from_rgb(30, 30, 36);
/// Elevated surface — dialogs, tooltips, popups.
pub const BG_ELEVATED: Color32 = Color32::from_rgb(38, 38, 46);

// --- Borders ---
/// Muted slate — default borders.
pub const BORDER: Color32 = Color32::from_rgb(55, 55, 65);
/// Slightly brighter — focused/hovered borders.
pub const BORDER_FOCUS: Color32 = Color32::from_rgb(80, 80, 95);

// --- Text ---
/// Near-white — primary text.
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(230, 230, 235);
/// Muted gray — secondary/label text.
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(140, 140, 155);
/// Dimmed — disabled/placeholder text.
pub const TEXT_DISABLED: Color32 = Color32::from_rgb(85, 85, 100);

// --- Accents ---
/// Orange (CodeRabbit-ish) — primary accent.
pub const ACCENT_PRIMARY: Color32 = Color32::from_rgb(245, 145, 50);
/// Orange dimmed — for less prominent accent uses.
pub const ACCENT_PRIMARY_DIM: Color32 = Color32::from_rgb(180, 105, 35);
/// Subtle teal/green — secondary accent (good/ok states).
pub const ACCENT_SECONDARY: Color32 = Color32::from_rgb(75, 195, 175);

// --- Semantic ---
/// Amber — warning states.
pub const WARNING: Color32 = Color32::from_rgb(235, 180, 50);
/// Red — danger/error states (used sparingly).
pub const DANGER: Color32 = Color32::from_rgb(220, 65, 65);
/// Green — bullish / positive.
pub const BULLISH: Color32 = Color32::from_rgb(50, 195, 120);
/// Red — bearish / negative.
pub const BEARISH: Color32 = Color32::from_rgb(220, 65, 80);

// --- Chart-specific ---
/// Grid lines — very subtle.
pub const GRID: Color32 = Color32::from_rgb(40, 40, 48);
/// Crosshair line.
pub const CROSSHAIR: Color32 = Color32::from_rgb(120, 120, 140);
/// VWAP line.
pub const VWAP: Color32 = Color32::from_rgb(160, 130, 220);
/// Last traded price line + badge.
pub const LAST_PRICE: Color32 = Color32::from_rgb(200, 200, 210);

// --- Badges ---
/// LIVE badge background.
pub const BADGE_LIVE: Color32 = Color32::from_rgb(50, 195, 120);
/// REPLAY badge background.
pub const BADGE_REPLAY: Color32 = Color32::from_rgb(100, 140, 220);
/// Quality GOOD.
pub const QUALITY_GOOD: Color32 = Color32::from_rgb(50, 195, 120);
/// Quality DEGRADED.
pub const QUALITY_DEGRADED: Color32 = Color32::from_rgb(235, 180, 50);
/// Quality BAD.
pub const QUALITY_BAD: Color32 = Color32::from_rgb(220, 65, 65);
