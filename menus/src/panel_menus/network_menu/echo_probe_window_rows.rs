use std::time::Duration;

use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::network_connectivity::icmp_echo_probes::{
    ProbeOutcome, ProbeWindow,
};
use sottomano_toml_config::severity::Severity;
use uom::si::ratio::percent;

const WARNING_ROUND_TRIP: Duration = Duration::from_millis(100);
const CRITICAL_ROUND_TRIP: Duration = Duration::from_millis(300);
const WARNING_LOSS_PERCENT: f64 = 5.0;
const CRITICAL_LOSS_PERCENT: f64 = 20.0;

#[must_use]
pub fn probe_window_severity(window: &ProbeWindow) -> Severity {
    let loss_percent = window.loss_share().get::<percent>();
    let round_trip_level = match window.median_round_trip() {
        Some(round_trip) if round_trip >= CRITICAL_ROUND_TRIP => Severity::Critical,
        Some(round_trip) if round_trip >= WARNING_ROUND_TRIP => Severity::Warning,
        Some(_) => Severity::Normal,
        None if window.outcomes.is_empty() => Severity::Quiet,
        None => Severity::Critical,
    };
    let loss_level = if loss_percent >= CRITICAL_LOSS_PERCENT {
        Severity::Critical
    } else if loss_percent >= WARNING_LOSS_PERCENT {
        Severity::Warning
    } else {
        Severity::Quiet
    };
    round_trip_level.max(loss_level)
}

#[must_use]
pub fn probe_window_section(title: impl Into<SectionTitle>, window: &ProbeWindow) -> Section {
    let latest = match window.latest_outcome() {
        Some(ProbeOutcome::Answered(round_trip)) => Some(LabeledValue::new(
            "Latest",
            Quantity::round_trip(round_trip),
        )),
        Some(ProbeOutcome::Lost) => Some(LabeledValue::new("Latest", "no reply")),
        None => None,
    };
    let median = window
        .median_round_trip()
        .map(|round_trip| LabeledValue::new("Median", Quantity::round_trip(round_trip)));
    Section::new(
        title,
        dictionary_table(
            [LabeledValue::new("Host", window.host.to_string())]
                .into_iter()
                .chain(latest)
                .chain(median)
                .chain([LabeledValue::new(
                    format!("Loss of last {}", window.outcomes.len()),
                    Quantity::share(window.loss_share()),
                )
                .level(probe_window_severity(window))]),
        ),
    )
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use super::*;

    fn recorded_probe_window(outcomes: &[ProbeOutcome]) -> ProbeWindow {
        outcomes.iter().fold(
            ProbeWindow::empty(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            |window, outcome| window.recorded(*outcome),
        )
    }

    #[test]
    fn fast_answers_without_loss_are_quiet() {
        let window =
            recorded_probe_window(&[ProbeOutcome::Answered(Duration::from_millis(12)); 10]);
        assert_eq!(probe_window_severity(&window), Severity::Normal);
    }

    #[test]
    fn heavy_loss_is_critical_even_when_answers_are_fast() {
        let window = recorded_probe_window(&[
            ProbeOutcome::Answered(Duration::from_millis(12)),
            ProbeOutcome::Lost,
            ProbeOutcome::Lost,
            ProbeOutcome::Answered(Duration::from_millis(12)),
        ]);
        assert_eq!(probe_window_severity(&window), Severity::Critical);
    }

    #[test]
    fn no_answers_at_all_is_critical() {
        let window = recorded_probe_window(&[ProbeOutcome::Lost; 3]);
        assert_eq!(probe_window_severity(&window), Severity::Critical);
    }
}
