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

// --- Extended Palette ---
/// Alternating row background for tables.
pub const BG_ROW_ALT: Color32 = Color32::from_rgb(26, 26, 32);
/// Subtle orange glow for selected/highlighted items.
pub const BG_HIGHLIGHT: Color32 = Color32::from_rgba_premultiplied(245, 145, 50, 20);
/// Subtle separator / lighter border.
pub const BORDER_LIGHT: Color32 = Color32::from_rgb(45, 45, 55);
/// Bullish dim (low-alpha for volume bar backgrounds).
pub const BULLISH_DIM: Color32 = Color32::from_rgba_premultiplied(30, 130, 75, 50);
/// Bearish dim (low-alpha for volume bar backgrounds).
pub const BEARISH_DIM: Color32 = Color32::from_rgba_premultiplied(160, 45, 55, 50);
/// Bullish bright (for whale trades / strong highlights).
pub const BULLISH_BRIGHT: Color32 = Color32::from_rgb(60, 230, 140);
/// Bearish bright (for whale trades / strong highlights).
pub const BEARISH_BRIGHT: Color32 = Color32::from_rgb(255, 75, 90);

// --- Font Size Constants ---
pub const FONT_TITLE: f32 = 16.0;
pub const FONT_HEADER: f32 = 13.0;
pub const FONT_BODY: f32 = 11.0;
pub const FONT_SMALL: f32 = 10.0;
pub const FONT_TINY: f32 = 9.0;

// --- Spacing Constants ---
pub const PANEL_PADDING: f32 = 8.0;
pub const SECTION_GAP: f32 = 12.0;
pub const ITEM_GAP: f32 = 4.0;
