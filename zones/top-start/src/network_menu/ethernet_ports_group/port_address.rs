use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::{Caption, SectionBody, SectionContent},
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        ethernet_connection::{EthernetDetailsSource, PortLink},
        icmp_gateway_latency::GatewayLatenciesSource,
        network_manager_proxies::LinkPhase,
    },
};
use sottomano_toml_config::Config;

use super::ethernet_port::{EthernetIndicatorMessage, EthernetPortGroup, EthernetPortInput};
use crate::network_menu::interface_address_sections::{
    AddressFamily, InterfaceAddressIndicator, family_address_section, family_router_section,
};

pub struct PortAddress {
    pub state: ChildState,
    pub family: AddressFamily,
    pub sections: BTreeMap<PortAddressSection, SectionNode<PortAddress>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortAddressSection {
    Address,
    Router,
}

impl From<AddressFamily> for PortAddress {
    fn from(family: AddressFamily) -> Self {
        Self {
            state: ChildState::default(),
            family,
            sections: BTreeMap::from([
                (
                    PortAddressSection::Address,
                    SectionNode::<PortAddress>::listed(
                        EthernetDetailsSource::NAME,
                        |node, input, _config, _clock| {
                            input.port_detail_section(|details| {
                                let PortLink::Up(addressing) = &details.link else {
                                    return SectionBody {
                                        caption: Caption::Uncaptioned,
                                        content: SectionContent::Paragraph(
                                            "the link is down".into(),
                                        ),
                                    };
                                };
                                family_address_section(
                                    node.family,
                                    &addressing.ipv4,
                                    &addressing.ipv6,
                                )
                            })
                        },
                    ),
                ),
                (
                    PortAddressSection::Router,
                    SectionNode::<PortAddress>::listed(
                        GatewayLatenciesSource::NAME,
                        |node, input, config, _clock| {
                            input.gateways.gateway_latencies.section(|latencies| {
                                family_router_section(
                                    latencies,
                                    &input.port.name,
                                    node.family,
                                    config.panel_menus.network.reachability.latency,
                                )
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for PortAddress {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.family.title())
    }
}

impl Index<PortAddressSection> for PortAddress {
    type Output = SectionNode<PortAddress>;

    fn index(&self, section: PortAddressSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for PortAddress {
    type ChildKey = PortAddressSection;
    type Child = SectionNode<PortAddress>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = EthernetPortInput<'parent>;
    type Message = EthernetIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = PortAddressSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<EthernetPortGroup> for PortAddress {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: EthernetPortInput<'_>, _clock: Clock) -> Presence {
        match input.port.link_state {
            LinkPhase::Up => Presence::Listed,
            LinkPhase::Switching | LinkPhase::Down => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        InterfaceAddressIndicator {
            family: self.family,
        }
        .glyph()
        .into()
    }

    fn icon<'node>(
        &'node self,
        _input: EthernetPortInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, EthernetIndicatorMessage> {
        IconGlyph::from(
            InterfaceAddressIndicator {
                family: self.family,
            }
            .glyph(),
        )
        .view(config.theme.font.icon_size_px, text_color)
    }
}
