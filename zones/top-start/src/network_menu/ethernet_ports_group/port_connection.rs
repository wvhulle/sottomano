use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures,
        PowerGlyph, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_ethernet_port;
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        ethernet_connection::{ConnectionProfile, EthernetDetailsSource, Port, PortLink},
        network_manager_proxies::LinkPhase,
    },
};
use sottomano_toml_config::Config;

use super::ethernet_port::{EthernetIndicatorMessage, EthernetPortGroup, EthernetPortInput};
use crate::network_menu::{
    discovery_freshness::DiscoveryFreshness, interface_address_sections::link_stats_rows,
};

fn link_detail_section(port: &Port) -> SectionBody {
    let PortLink::Up(link) = &port.link else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the link is down".into()),
        };
    };
    let profile_row = match &link.connection {
        ConnectionProfile::Named(profile) => {
            Some(LabeledValue::new("Network Profile", profile.as_str()))
        }
        ConnectionProfile::Unassigned => None,
    };
    SectionBody::from(dictionary_table(profile_row.into_iter().chain(
        link_stats_rows("Link Speed", link.speed, link.mtu, link.fault_counters),
    )))
}

pub struct PortConnection {
    pub state: ChildState,
    pub sections: BTreeMap<PortConnectionSection, SectionNode<PortConnection>>,
    pub press_states: PressStates<PortConnection, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortConnectionSection {
    Port,
    LinkDetail,
}

impl Default for PortConnection {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    PortConnectionSection::Port,
                    SectionNode::<PortConnection>::listed(
                        "Port",
                        |_node, input, _config, _clock| {
                            input.discovery.section(|_| {
                                SectionBody::from(dictionary_table([
                                    LabeledValue::new("Port", input.port.name.as_str()),
                                    LabeledValue::new("Connection", input.port.link_state.label()),
                                ]))
                            })
                        },
                    ),
                ),
                (
                    PortConnectionSection::LinkDetail,
                    SectionNode::<PortConnection>::listed(
                        EthernetDetailsSource::NAME,
                        |_node, input, _config, _clock| {
                            input.port_detail_section(link_detail_section)
                        },
                    ),
                ),
            ]),
            press_states: PressStates::<PortConnection, SwitchPosition>::switched(
                |_node, input| PressOffer::Offered(SwitchPosition::from(input.port.link_state)),
                SwitchPressTexts {
                    turns_on: "connect this Ethernet port",
                    turns_off: "disconnect this Ethernet port",
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: EthernetIndicatorMessage::ConnectionToggled,
                },
            ),
        }
    }
}

impl Display for PortConnection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Connection")
    }
}

impl Index<PortConnectionSection> for PortConnection {
    type Output = SectionNode<PortConnection>;

    fn index(&self, section: PortConnectionSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for PortConnection {
    type ChildKey = PortConnectionSection;
    type Child = SectionNode<PortConnection>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = EthernetPortInput<'parent>;
    type Message = EthernetIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = PortConnectionSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<EthernetPortGroup> for PortConnection {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ToggleRight(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: EthernetPortInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, EthernetIndicatorMessage> {
        let link_state = input.port.link_state;
        let glyph = match link_state {
            LinkPhase::Up => self.node_glyph(),
            LinkPhase::Switching | LinkPhase::Down => Phosphor::ToggleLeft(Weight::Regular).into(),
        };
        status_glyph(
            glyph,
            StatusLook::from(link_state),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: EthernetPortInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, EthernetIndicatorMessage> {
        ControlledValue::Uncontrolled(
            DiscoveryFreshness::from(input.discovery)
                .value(&())
                .view(config, |()| {
                    PowerGlyph::Switch(SwitchPosition::from(input.port.link_state)).view(config)
                }),
        )
    }

    fn update(
        &mut self,
        message: EthernetIndicatorMessage,
        input: EthernetPortInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<EthernetIndicatorMessage>> {
        let BusLink::Connected(system_bus) = input.system_bus else {
            return NodeAction::None;
        };
        match message {
            EthernetIndicatorMessage::ConnectionToggled => logged_failure_task(
                format!("toggle Ethernet port {}", input.port.name),
                toggle_ethernet_port(system_bus.clone(), input.port.name.clone()),
            )
            .into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        input: EthernetPortInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, EthernetIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
