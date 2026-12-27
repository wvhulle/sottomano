use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndexedIndicator, IndicatorNode,
        IndicatorState, NodeAction, PowerGlyph, PressStates, SectionNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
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

pub struct PortConnection;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortConnectionSection {
    Port,
    LinkDetail,
}

pub fn port_connection_indicator()
-> IndexedIndicator<PortConnection, PortConnectionSection, SwitchPosition, EthernetPortGroup> {
    IndexedIndicator {
        node: PortConnection,
        sections: BTreeMap::from([
            (
                PortConnectionSection::Port,
                SectionNode::<PortConnection, EthernetPortGroup>::listed(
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
                SectionNode::<PortConnection, EthernetPortGroup>::listed(
                    EthernetDetailsSource::NAME,
                    |_node, input, _config, _clock| input.port_detail_section(link_detail_section),
                ),
            ),
        ]),
        press_states: PressStates::switched(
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

impl Display for PortConnection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Connection")
    }
}

impl IndicatorNode<EthernetPortGroup> for PortConnection {
    fn icon<'node>(
        &'node self,
        input: EthernetPortInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, EthernetIndicatorMessage> {
        let link_state = input.port.link_state;
        let glyph = match link_state {
            LinkPhase::Up => Phosphor::ToggleRight(Weight::Regular),
            LinkPhase::Switching | LinkPhase::Down => Phosphor::ToggleLeft(Weight::Regular),
        };
        status_glyph(
            glyph.into(),
            StatusLook::from(link_state),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: EthernetPortInput<'node>,
        _state: &IndicatorState,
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
        _state: &mut ChildState,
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
}
