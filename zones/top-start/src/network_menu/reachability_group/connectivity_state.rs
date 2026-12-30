use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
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
    pub state: ChildState,
    pub connectivity: LatestSourceValue<UplinkConnectivitySource>,
    pub sections: BTreeMap<UplinkStateSection, SectionNode<UplinkState>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UplinkStateSection {
    Connectivity,
}

impl Default for UplinkState {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            connectivity: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                UplinkStateSection::Connectivity,
                SectionNode::<UplinkState>::listed(
                    UplinkConnectivitySource::NAME,
                    |node, _input, _config, _clock| {
                        node.connectivity.section(|uplink| SectionBody {
                            caption: Caption::Captioned(
                                "NetworkManager's own check whether the internet answers or a \
                                 login portal is in the way."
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
        }
    }
}

impl Display for UplinkState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(UplinkConnectivitySource::NAME)
    }
}

impl Index<UplinkStateSection> for UplinkState {
    type Output = SectionNode<UplinkState>;

    fn index(&self, section: UplinkStateSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for UplinkState {
    type ChildKey = UplinkStateSection;
    type Child = SectionNode<UplinkState>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ReachabilityInput<'parent>;
    type Message = ReachabilityIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = UplinkStateSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ReachabilityGroup> for UplinkState {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::CloudCheck(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: ReachabilityInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ReachabilityIndicatorMessage> {
        let connectivity = self.connectivity.get().map(|uplink| uplink.connectivity);
        let glyph = match connectivity {
            Some(Connectivity::Full) | None => self.node_glyph(),
            Some(Connectivity::Portal | Connectivity::Limited) => {
                Phosphor::Cloud(Weight::Regular).into()
            }
            Some(Connectivity::Offline) => Phosphor::CloudSlash(Weight::Regular).into(),
        };
        let look = match connectivity {
            Some(connectivity) => StatusLook {
                severity: severity(connectivity),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        status_glyph(
            glyph,
            self.state.indicator().recovery.shown_look(look, clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: ReachabilityInput<'node>,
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
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ReachabilityIndicatorMessage>> {
        let ReachabilityIndicatorMessage::Connectivity(delivery) = message else {
            return NodeAction::None;
        };
        self.connectivity.receive(delivery, clock);
        match self.connectivity.get() {
            Some(uplink) => {
                self.state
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
