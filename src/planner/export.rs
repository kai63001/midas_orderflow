#![allow(dead_code)]

use super::suggestions::{TradePlan, TrailingMode};
use crate::signals::signal_types::SignalDirection;

/// Format trade plan as a copyable text string.
pub fn format_levels(plan: &TradePlan) -> String {
    let dir = match plan.direction {
        SignalDirection::Long => "LONG",
        SignalDirection::Short => "SHORT",
    };

    let mut lines = Vec::new();
    lines.push(format!("--- {} Trade Plan ---", dir));
    lines.push(format!(
        "Entry: {:.2} (ideal) / {:.2} (worst) [{}]",
        plan.entry_zone.ideal, plan.entry_zone.worst, plan.entry_zone.strategy
    ));
    lines.push(format!(
        "SL: {:.2} ({} ticks buffer) — {}",
        plan.stop_loss.price, plan.stop_loss.buffer_ticks, plan.stop_loss.reason
    ));
    lines.push(format!("TP1: {:.2}", plan.take_profit_1));
    if let Some(tp2) = plan.take_profit_2 {
        lines.push(format!("TP2: {:.2}", tp2));
    }
    lines.push(format!("Trail: {}", plan.trailing_mode));
    lines.push(format!("R:R = {:.2}", plan.risk_reward));

    for note in &plan.notes {
        lines.push(format!("Note: {}", note));
    }

    lines.join("\n")
}

/// Format as a short template for saving.
pub fn format_template(plan: &TradePlan, symbol: &str) -> String {
    let dir = match plan.direction {
        SignalDirection::Long => "L",
        SignalDirection::Short => "S",
    };
    let trail = match plan.trailing_mode {
        TrailingMode::Fixed => "FIX",
        TrailingMode::SwingStructure => "SWG",
        TrailingMode::Vwap => "VWAP",
    };

    format!(
        "{} {} E:{:.2} SL:{:.2} TP:{:.2} RR:{:.2} [{}]",
        symbol,
        dir,
        plan.entry_zone.ideal,
        plan.stop_loss.price,
        plan.take_profit_1,
        plan.risk_reward,
        trail
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::suggestions::*;
    use crate::signals::signal_types::SignalDirection;

    #[test]
    fn format_levels_output() {
        let plan = TradePlan {
            direction: SignalDirection::Long,
            entry_zone: EntryZone {
                ideal: 42_500.0,
                worst: 42_500.20,
                strategy: EntryStrategy::JoinAtLevel,
            },
            stop_loss: StopLevel {
                price: 42_490.0,
                buffer_ticks: 8,
                reason: "Behind support".into(),
            },
            take_profit_1: 42_550.0,
            take_profit_2: Some(42_600.0),
            trailing_mode: TrailingMode::SwingStructure,
            risk_reward: 5.0,
            notes: vec!["R:R = 5.00".into()],
        };

        let text = format_levels(&plan);
        assert!(text.contains("LONG Trade Plan"));
        assert!(text.contains("42500.00"));
        assert!(text.contains("TP2: 42600.00"));
    }

    #[test]
    fn format_template_output() {
        let plan = TradePlan {
            direction: SignalDirection::Short,
            entry_zone: EntryZone {
                ideal: 42_600.0,
                worst: 42_599.80,
                strategy: EntryStrategy::FrontRun,
            },
            stop_loss: StopLevel {
                price: 42_610.0,
                buffer_ticks: 5,
                reason: "test".into(),
            },
            take_profit_1: 42_500.0,
            take_profit_2: None,
            trailing_mode: TrailingMode::Fixed,
            risk_reward: 10.0,
            notes: vec![],
        };

        let tmpl = format_template(&plan, "BTCUSDT");
        assert!(tmpl.contains("BTCUSDT S"));
        assert!(tmpl.contains("[FIX]"));
    }
}
