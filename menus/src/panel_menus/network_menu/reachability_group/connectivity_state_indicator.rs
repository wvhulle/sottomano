use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::{
        network_manager_proxies::Connectivity, nm_uplink_connectivity::UplinkConnectivity,
    },
};
use sottomano_toml_config::severity::{Crossing, Severity, SeverityLimits};

use super::ReachabilityGroup;
use crate::group_indicators::{
    group_indicator::GroupIndicator, indicator_alert::IndicatorAlert, panel_node::NodeAlerts,
};

pub(super) const CONNECTIVITY_GLYPH: Phosphor = Phosphor::CloudCheck(Weight::Regular);

const CONNECTIVITY_LIMITS: SeverityLimits<Connectivity> = SeverityLimits {
    warning: Connectivity::Portal,
    critical: Connectivity::Offline,
};

fn severity(connectivity: Connectivity) -> Severity {
    Crossing::AtOrAbove.severity(&connectivity, &CONNECTIVITY_LIMITS)
}

fn uplink_connectivity_hover_card(uplink: UplinkConnectivity) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Status",
            "NetworkManager's own check whether the internet answers or a login portal is in the \
             way.",
        ),
        dictionary_table([
            LabeledValue::new("Internet", uplink.connectivity.to_string())
                .level(severity(uplink.connectivity)),
        ]),
    )]
}

pub(super) fn uplink_connectivity_alert(uplink: UplinkConnectivity) -> IndicatorAlert {
    IndicatorAlert::crossing(
        UplinkConnectivity::NAME,
        Crossing::AtOrAbove,
        &uplink.connectivity,
        &CONNECTIVITY_LIMITS,
        |connectivity| format!("connectivity {connectivity}"),
    )
    .also_from_menu_handle()
}

pub(super) fn uplink_connectivity_indicator(uplink: &UplinkConnectivity) -> GroupIndicator<'_> {
    let glyph = match uplink.connectivity {
        Connectivity::Full => Phosphor::CloudCheck(Weight::Regular),
        Connectivity::Portal | Connectivity::Limited => Phosphor::Cloud(Weight::Regular),
        Connectivity::Offline => Phosphor::CloudSlash(Weight::Regular),
    };
    GroupIndicator::glyph_only(UplinkConnectivity::NAME, glyph.into())
        .with_alert(uplink_connectivity_alert(*uplink))
        .with_hover_card(Box::new(move |_| uplink_connectivity_hover_card(*uplink)))
}

impl ReachabilityGroup {
    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, clock: Clock) -> NodeAlerts {
        self.connectivity
            .get()
            .map(|uplink| {
                uplink_connectivity_alert(*uplink).node_alerts(
                    IndicatorGroupIdentity::sole(IndicatorGroupFamily::Reachability),
                    locale,
                    clock,
                )
            })
            .into_iter()
            .collect()
    }

    pub(super) fn connectivity_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.connectivity.indicator_rows(
            |held_snapshot| vec![uplink_connectivity_indicator(held_snapshot)],
            CONNECTIVITY_GLYPH.into(),
        )
    }
}

#[cfg(test)]
mod connectivity_severity_tests {
    use sottomano_system_readings::network_connectivity::network_manager_proxies::Connectivity;
    use sottomano_toml_config::severity::Severity;

    use super::severity;

    #[test]
    fn connectivity_keeps_its_severities() {
        assert_eq!(severity(Connectivity::Full), Severity::Normal);
        assert_eq!(severity(Connectivity::Portal), Severity::Warning);
        assert_eq!(severity(Connectivity::Limited), Severity::Warning);
        assert_eq!(severity(Connectivity::Offline), Severity::Critical);
    }
}
