use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::network_connectivity::icmp_echo_probes::{
    ProbeOutcome, ProbeWindow,
};
use sottomano_toml_config::{
    configured_quantities::ConfiguredDuration,
    severity::{Crossing, Severity, SeverityLimits},
};
use uom::si::ratio::percent;

const WARNING_LOSS_PERCENT: f64 = 5.0;
const CRITICAL_LOSS_PERCENT: f64 = 20.0;

#[must_use]
pub fn probe_window_severity(
    window: &ProbeWindow,
    latency: SeverityLimits<ConfiguredDuration>,
) -> Severity {
    let loss_percent = window.loss_share().get::<percent>();
    let round_trip_level = match window.median_round_trip() {
        Some(round_trip) => Crossing::AtOrAbove.severity(&round_trip, &latency.converted()),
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
pub fn probe_window_section(
    window: &ProbeWindow,
    latency: SeverityLimits<ConfiguredDuration>,
) -> SectionBody {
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
    SectionBody::from(dictionary_table(
        [LabeledValue::new("Host", window.host.to_string())]
            .into_iter()
            .chain(latest)
            .chain(median)
            .chain([LabeledValue::new(
                format!("Loss of last {}", window.outcomes.len()),
                Quantity::share(window.loss_share()),
            )
            .level(probe_window_severity(window, latency))]),
    ))
}

#[cfg(test)]
mod latency_limit_tests {
    use std::{
        net::{IpAddr, Ipv4Addr},
        time::Duration,
    };

    use sottomano_system_readings::network_connectivity::icmp_echo_probes::{
        ProbeOutcome, ProbeWindow,
    };
    use sottomano_toml_config::severity::{Severity, SeverityLimits};

    use super::probe_window_severity;

    #[test]
    fn configured_limits_decide_the_level() {
        let answered_in_fifty_milliseconds = ProbeWindow {
            host: IpAddr::V4(Ipv4Addr::LOCALHOST),
            outcomes: [ProbeOutcome::Answered(Duration::from_millis(50))].into(),
        };
        let level_with = |warning, critical| {
            probe_window_severity(
                &answered_in_fifty_milliseconds,
                SeverityLimits {
                    warning: Duration::from_millis(warning),
                    critical: Duration::from_millis(critical),
                }
                .converted(),
            )
        };
        assert_eq!(level_with(100, 300), Severity::Normal);
        assert_eq!(level_with(50, 300), Severity::Warning);
        assert_eq!(level_with(20, 50), Severity::Critical);
    }
}
