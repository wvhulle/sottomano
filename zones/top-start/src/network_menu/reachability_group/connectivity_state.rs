use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::popovers::ControlledValue;
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndexedIndicator, IndicatorNode, IndicatorState, Liveness, NodeAction,
    NodeValue, PressStates, SectionNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        network_manager_proxies::Connectivity, nm_uplink_connectivity::UplinkConnectivitySource,
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

use super::{ReachabilityGroup, ReachabilityIndicatorMessage, ReachabilityInput};

const CONNECTIVITY_LIMITS: SeverityLimits<Connectivity> = SeverityLimits {
    warning: Connectivity::Portal,
    critical: Connectivity::Offline,
};

fn severity(connectivity: Connectivity) -> Severity {
    Crossing::AtOrAbove.severity(&connectivity, &CONNECTIVITY_LIMITS)
}

pub struct UplinkState {
    pub connectivity: LatestSourceValue<UplinkConnectivitySource>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UplinkStateSection {
    Connectivity,
}

pub fn uplink_state_indicator()
-> IndexedIndicator<UplinkState, UplinkStateSection, (), ReachabilityGroup> {
    IndexedIndicator {
        node: UplinkState {
            connectivity: LatestSourceValue::default(),
        },
        sections: BTreeMap::from([(
            UplinkStateSection::Connectivity,
            SectionNode::<UplinkState, ReachabilityGroup>::listed(
                UplinkConnectivitySource::NAME,
                |node, _input, _config, _clock| {
                    node.connectivity.section(|uplink| SectionBody {
                        caption: Caption::Captioned(
                            "NetworkManager's own check whether the internet answers or a login \
                             portal is in the way."
                                .into(),
                        ),
                        content: SectionContent::Table(dictionary_table([LabeledValue::new(
                            "Internet",
                            uplink.connectivity.to_string(),
                        )
                        .level(severity(uplink.connectivity))])),
                    })
                },
            ),
        )]),
        press_states: PressStates::default(),
    }
}

impl Display for UplinkState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(UplinkConnectivitySource::NAME)
    }
}

impl IndicatorNode<ReachabilityGroup> for UplinkState {
    fn icon<'node>(
        &'node self,
        _input: ReachabilityInput<'node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ReachabilityIndicatorMessage> {
        let connectivity = self.connectivity.get().map(|uplink| uplink.connectivity);
        let glyph = match connectivity {
            Some(Connectivity::Full) | None => Phosphor::CloudCheck(Weight::Regular),
            Some(Connectivity::Portal | Connectivity::Limited) => Phosphor::Cloud(Weight::Regular),
            Some(Connectivity::Offline) => Phosphor::CloudSlash(Weight::Regular),
        };
        let look = match connectivity {
            Some(connectivity) => StatusLook {
                severity: severity(connectivity),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        status_glyph(
            glyph.into(),
            state.recovery.shown_look(look, clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: ReachabilityInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ReachabilityIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&self.connectivity).view(config, |_| Space::new().into()),
        )
    }

    fn update(
        &mut self,
        message: ReachabilityIndicatorMessage,
        _input: ReachabilityInput<'_>,
        state: &mut ChildState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ReachabilityIndicatorMessage>> {
        let ReachabilityIndicatorMessage::Connectivity(delivery) = message else {
            return NodeAction::None;
        };
        self.connectivity.receive(delivery, clock);
        match self.connectivity.get() {
            Some(uplink) => {
                state
                    .indicator_mut()
                    .observed(severity(uplink.connectivity), config, clock)
            }
            None => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        input: ReachabilityInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<ReachabilityIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(UplinkConnectivitySource { system_bus })
                })
                .map(ReachabilityIndicatorMessage::Connectivity),
        }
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
