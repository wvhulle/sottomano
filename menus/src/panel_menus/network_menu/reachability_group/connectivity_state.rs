use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::{
        network_manager_proxies::Connectivity, nm_uplink_connectivity::UplinkConnectivity,
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

use super::{
    ReachabilityBusRequest, ReachabilityGroup, ReachabilityInteraction, ReachabilityMessage,
};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::NodeIcon,
    panel_node::{Held, Indicator, NodeAlerts, PanelNode, Refresh},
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
}

pub struct UplinkState<'model> {
    pub reachability: &'model ReachabilityGroup,
}

impl<'model> PanelNode<'model> for UplinkState<'model> {
    type Message = ReachabilityMessage;
    type Interaction = ReachabilityInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(UplinkConnectivity::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self
                .reachability
                .connectivity
                .get()
                .map(|uplink| uplink.connectivity)
            {
                Some(Connectivity::Full) => Phosphor::CloudCheck(Weight::Regular),
                Some(Connectivity::Portal | Connectivity::Limited) => {
                    Phosphor::Cloud(Weight::Regular)
                }
                Some(Connectivity::Offline) => Phosphor::CloudSlash(Weight::Regular),
                None => CONNECTIVITY_GLYPH,
            }
            .into(),
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.reachability
            .connectivity
            .sections_described_by(|uplink| uplink_connectivity_hover_card(*uplink))
    }
}

impl<'model> Indicator<'model> for UplinkState<'model> {
    type Reading = UplinkConnectivity;

    fn reading(&self) -> Held<'model, UplinkConnectivity> {
        Held::from(&self.reachability.connectivity)
    }

    fn alert(
        &self,
        uplink: &'model UplinkConnectivity,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        uplink_connectivity_alert(*uplink)
    }

    fn refresh(&self, _config: &Config) -> Refresh<ReachabilityMessage, ReachabilityInteraction> {
        Refresh::Interaction(ReachabilityInteraction::OnBuses(
            ReachabilityBusRequest::Refresh,
        ))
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
