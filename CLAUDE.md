# CLAUDE.md

> Project: **MIDAS** — Desktop-only Orderflow Analytics (CodeRabbit-style Modern Retro)  
> Primary target: **Binance Perp Futures** (prototype + validate UX/perf + build signal engine)  
> Future target (NOT implemented now): **CME Futures (GC / NQ / ES)** via the same unified event model + instrument profiles  
> Key goals: **60 FPS**, **low-latency**, **Bookmap-like heatmap**, **footprint**, **CVD**, **absorption**, and **explainable swing auto-signals**  
> IMPORTANT: **Analysis/visualization only. No order placement, no broker/exchange execution UI.**

---

## 1) Non-negotiable Goals

- **Desktop only (NO WebView)**: Rust + wgpu + egui.
- **macOS first-class** (Apple Silicon + Intel), plus Windows/Linux later.
- **Performance-first**: 60 FPS under heavy load (heatmap + footprint + DOM + replay).
- **Deterministic engine**: same input stream → identical outputs (critical for replay + debugging).
- **Explainable signals**: every signal must provide a short “why” list + score breakdown.
- **Analysis-only**: do **NOT** implement order placement, OCO/brackets, broker connectors, or execution buttons.
- **Future-ready architecture**: logic never depends on Binance-specific fields; only adapters do.

---

## 2) Fixed Tech Stack

- Rust (edition 2024)
- UI: egui (docking, hotkeys, panels)
- GPU: wgpu (Metal on macOS)
- Concurrency: threads + non-blocking channels or lock-free ring buffer
- Logging: tracing (throttled)

**Do NOT use**

- Tauri/Wails/Electron/WebView
- Heavy dependencies without strong justification

---

## 3) Visual Style System (CodeRabbit-style Modern Retro) — REQUIRED

This is **not CRT**. The look should resemble **CodeRabbit**: dark, clean, mono-technical, orange accents, subtle texture.

### 3.1 Design principles

- **Modern retro**: minimalist “devtool” vibe (monospace + crisp panels + orange highlight).
- **Low visual noise**: no neon, no heavy glow, no thick scanlines.
- **Hierarchy first**: big type where needed, clear spacing, few accent colors.

### 3.2 Color tokens (guidance)

- Background: deep charcoal (near-black, slightly warm)
- Panel: slightly lighter charcoal
- Border: muted slate
- Text primary: near-white
- Text secondary: muted gray
- Accent primary: **orange** (CodeRabbit-ish)
- Accent secondary: subtle teal/green (sparingly, for “good/ok” states)
- Warning: amber; Danger: red (sparingly)

### 3.3 Typography

- UI: clean sans (if available) for headers/buttons
- Data: monospace for prices/time/metrics/tables
- Rules:
  - Use **monospace** for numbers everywhere (prevents jitter).
  - Keep headings large and simple; avoid decorative fonts.

### 3.4 Surfaces & components

- Panels: soft rounded corners (8–12px feel), subtle shadow, crisp borders.
- Buttons: solid dark with orange outline on focus/active; filled orange for primary actions (analysis actions only).
- Tabs: pill-like, minimal, orange underline for active.
- Badges: small, mono, colored dot + label (LIVE, REPLAY, Q:GOOD/DEGRADED).

### 3.5 Texture (subtle only)

- Optional **fine grain** overlay at very low opacity.
- Optional **micro grid** in chart backgrounds.
- No CRT bloom. No thick scanlines.

---

## 4) UX / UI Layouts (Preset-first)

### 4.1 Preset Layouts (Required) — “Beginner / Simple flow”

Ship 3 preset layouts and a clear entry path:

1. **SIMPLE (Beginner default)**
   - Candles (clean)
   - Auto Signals (panel list)
   - Trade Planner (levels assistant)
   - Minimal extras; footprint/DOM hidden by default

2. **TRADING (Intermediate)**
   - Candles + Footprint (synced)
   - Auto Signals + Trade Planner
   - Optional CVD

3. **DEEP DIVE (Advanced)**
   - Candles + Footprint + DOM/Heatmap side
   - Absorption Lab + T&S + Replay tools

**Requirements**

- Top-bar control: `Layout: [SIMPLE | TRADING | DEEP DIVE]`
- Hotkeys: `F2` cycles layouts; `F3` toggles side docks; `F4` toggles heatmap overlay.
- Default on first launch: **SIMPLE**.

### 4.2 Primary Layout (Docking)

- Top bar: symbol, LIVE/REPLAY, bar type (TIME/TICK/RANGE), TF, FPS, latency, data quality indicator, layout switcher.
- Main region:
  - **Candlestick pane** (primary)
  - Optional: heatmap overlay (low opacity) or separate heatmap/DOM dock in DEEP DIVE
- Bottom region:
  - **Footprint pane** under candles, X-axis synced (hidden in SIMPLE)
- Tabs: CVD / Time&Sales / Absorption Lab / Trade Planner / Alerts / Replay / Settings

### 4.3 Interaction Rules (Must)

- Candlestick + footprint share **one X-axis controller** (`ChartState`).
- Pan/zoom/drag in any pane syncs all panes immediately.
- Crosshair sync across panes, with “pin” on click.
- LOD:
  - While dragging/zooming: simplify footprint (hide numbers; show blocks).
  - On mouse-up: render full detail.

---

## 5) Data Sources & Roadmap

### Implement NOW (Binance Perp)

- Trades stream (time&sales)
- L2 order book: snapshot + incremental deltas (must handle gaps/resync)
- Context inputs if available: funding / mark / index; OI later if feasible

### Design for LATER (CME GC/NQ/ES) — DO NOT IMPLEMENT NOW

- Same unified event model
- Instrument profiles: tick size, sessions, trading hours, roll schedule (later)

---

## 6) Unified Event Model (Vendor-agnostic)

All computations consume these types ONLY.

- `Trade { ts, price, qty, side }`
- `BookSnapshot { ts, bids: Vec<(price, qty)>, asks: Vec<(price, qty)> }`
- `BookDelta { ts, side, price, qty_change }`
- `Bar { start_ts, end_ts, ohlc, volume, delta, vwap, ... }`

### Instrument Profile (per symbol)

- `tick_size`, `lot_size`, `price_precision`, `qty_precision`
- `session_template` (for futures later)
- default thresholds (imbalance ratio, minVol, persistence windows, etc.)

---

## 7) Performance Architecture (Strict)

### Threads / Pipelines

1. **Ingest thread**
   - Parse WS messages
   - Track sequence IDs; detect gaps
   - Push unified events into non-blocking queue
   - If gap/resync occurs: emit `DataQualityEvent` and force snapshot refresh

2. **Aggregation / Compute thread**
   - Maintain state:
     - book depth
     - trades tape
     - bar builder (TIME/TICK/RANGE)
     - footprint buckets
     - CVD
     - heatmap tiles
     - liquidity map levels + persistence scoring
     - signal scoring + trade planning suggestions
   - Output **immutable snapshots** to UI (double-buffered)

3. **Render / UI thread**
   - Must not do heavy compute
   - Atomic swap to latest snapshot
   - Render only viewport + dirty regions
   - LOD when overloaded

### Rendering Rules

- Heatmap = tile-based texture atlas; partial updates only
- Avoid allocations in hot loops; reuse buffers
- Never lock a mutex in render thread
- If frame budget exceeded: degrade detail before dropping FPS

---

## 8) Core Visuals Specs

### Candlestick

- GPU-batched primitives/instancing
- Chart aesthetic: clean grid, muted lines, orange for key levels/VWAP highlight.
- Overlays:
  - session/day VWAP (anchored)
  - key levels (PDH/PDL, VAH/VAL/POC when available)
  - signal markers (small, minimal badges)

### Footprint (Separate, synced)

- Bar types: TIME / TICK / RANGE
- Cluster size: 1t/2t/4t
- Required:
  - per-level bid×ask, delta
  - imbalance + stacked imbalance
  - per-bar POC, optional value area
- Must render only visible bars; LOD during drag/zoom

### Bookmap-like Heatmap

- Derived from resting liquidity over time
- Must support:
  - liquidity persistence
  - sweep highlighting
  - pull/stack rate signals
- Style: muted, legible, no neon; orange highlight for “strong bands”.

### CVD

- Cumulative delta + slope
- Divergence markers optional

---

## 9) Liquidity Map (Required)

Shared “levels engine” used by:

- signals
- trade planner
- overlays

Sources (combined score):

- Heatmap persistence bands
- Volume profile levels (POC/VAH/VAL/HVN/LVN)
- Footprint zones (stacked imbalance clusters, absorption clusters, delta bursts)

Each level stores:

- `price`
- `strength_score (0–100)`
- `persistence_score`
- `pull_rate`, `stack_rate`
- `last_updated_ts`
- tags: `VAH/VAL/POC`, `BAND`, `ABSORB_ZONE`, etc.

---

## 10) Auto-Signals (Swing, Explainable) — v1

### Trading style constraints

- User trades primarily **5-minute TF**.
- Use **1H context** to reduce 5m noise.

### Regime Selector (1H context)

Regimes:

- `TREND_UP`, `TREND_DOWN`
- `BALANCED`
- `HIGH_VOL_CHAOS`

Mapping:

- BALANCED → Mean Reversion playbook
- TREND → Trend Ride playbook
- CHAOS → disable or only allow “sweep→reclaim” at high threshold

Signal set:

1. Trend Pullback Continuation
2. Value Area Edge Reversal
3. Liquidity Sweep → Reclaim
4. Breakout + Acceptance (close-beyond + retest-hold)

Scoring (0–100) breakdown:

- Context (0–30)
- Location (0–25)
- Trigger (0–35)
- Quality (0–10)

Threshold defaults:

- Mean Reversion: ≥ 78
- Trend Ride: ≥ 75
- Chaos: ≥ 85 (or disabled)

Guardrails:

- Cooldown per symbol: 10–15 minutes
- One-shot per level: 45–90 minutes
- Data quality gate: after resync/gap pause 1–3 minutes
- No-trade zone: abnormal spread / extreme volatility spike without structure

---

## 11) Selection State Model (Required) — avoid UX confusion

Explicitly define linking between:

- Auto Signals list
- Chart crosshair / viewport
- Trade Planner panel

Concepts:

- `ActiveSignalId` (optional)
- `PinnedCrosshair` (optional)
- `PlannerMode`: `LinkedToSignal | ManualFromCrosshair`

Behaviors:

- Clicking a signal row:
  - set `ActiveSignalId`
  - pin crosshair to signal anchor
  - highlight candle + footprint bar
  - set planner mode = `LinkedToSignal`

- Manual chart click:
  - pin crosshair
  - set planner mode = `ManualFromCrosshair`
  - clear `ActiveSignalId` unless user locks it

Trade Planner header must always show current mode:

- `Linked to: <SignalName> @ <time> [UNLINK]`
- or `Manual (from crosshair) [LINK TO SELECTED]`

If user scrolls/zooms away:

- linked signal remains linked unless unlinked
- show “off-screen anchor” indicator if anchor is not visible

---

## 12) Trade Planner (Orderflow-driven Entry/SL/TP Suggestions) — Analysis only

Purpose:

- Provide planning suggestions for entry/SL/TP using Liquidity Map + orderflow.
- No execution.

Outputs:

- Suggested entry zone (join vs front-run ideas)
- Suggested invalidation/SL level
- TP1/TP2 target levels
- Suggested trailing mode (analysis)
- After-fee sanity note (if configured)

UI requirements:

- Non-execution actions only: `[COPY LEVELS]`, `[SAVE TEMPLATE]`, `[EXPORT NOTE]`

Logic:

- Entry ideas: join/front-run only if persistence high and pull-rate low
- SL: behind defended zone + volatility buffer  
  `bufferTicks = max(2 ticks, round(0.15 * ATR(5m) / tick_size))`
- TP: next strong band / POC / VA mid / HVN depending on playbook

---

## 13) Replay / Recorder (Important)

- Record unified events to disk + replay.
- Determinism mandatory.

Tests:

- golden tests for:
  - book merge correctness
  - bar builder (TIME/TICK/RANGE)
  - footprint aggregation
  - CVD correctness
  - absorption scoring
  - sweep→reclaim detection

---

## 14) Coding Standards

- `cargo fmt`
- `cargo clippy -- -D warnings`
- No `unwrap()` in production paths (tests ok)
- Avoid allocations in hot loops; reuse buffers
- Render thread must never block on compute locks
- Throttled structured logging only

---

## 15) “Later: CME Futures” Notes (Do Not Implement Now)

- Add CME adapter → unified events.
- Add instrument profiles (ticks, sessions, hours, roll).
- Keep strategy + planner logic unchanged (only adapters/profiles change).

---
