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
        icmp_gateway_latency::GatewayLatenciesSource,
        network_manager_proxies::LinkPhase,
        wifi_connection::{AdapterAddressing, WifiDetailsSource},
    },
};
use sottomano_toml_config::Config;

use super::wifi_adapter::{WifiAdapterGroup, WifiAdapterInput, WifiIndicatorMessage};
use crate::network_menu::interface_address_sections::{
    AddressFamily, InterfaceAddressIndicator, family_address_section, family_router_section,
};

pub struct AdapterAddress {
    pub state: ChildState,
    pub family: AddressFamily,
    pub sections: BTreeMap<AdapterAddressSection, SectionNode<AdapterAddress>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdapterAddressSection {
    Address,
    Router,
}

impl From<AddressFamily> for AdapterAddress {
    fn from(family: AddressFamily) -> Self {
        Self {
            state: ChildState::default(),
            family,
            sections: BTreeMap::from([
                (
                    AdapterAddressSection::Address,
                    SectionNode::<AdapterAddress>::listed(
                        WifiDetailsSource::NAME,
                        |node, input, _config, _clock| {
                            input.adapter_detail_section(|details| {
                                let AdapterAddressing::Addressed(addressing) = &details.addressing
                                else {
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
                    AdapterAddressSection::Router,
                    SectionNode::<AdapterAddress>::listed(
                        GatewayLatenciesSource::NAME,
                        |node, input, config, _clock| {
                            input.gateways.gateway_latencies.section(|latencies| {
                                family_router_section(
                                    latencies,
                                    &input.adapter.device,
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

impl Display for AdapterAddress {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.family.title())
    }
}

impl Index<AdapterAddressSection> for AdapterAddress {
    type Output = SectionNode<AdapterAddress>;

    fn index(&self, section: AdapterAddressSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AdapterAddress {
    type ChildKey = AdapterAddressSection;
    type Child = SectionNode<AdapterAddress>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WifiAdapterInput<'parent>;
    type Message = WifiIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AdapterAddressSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WifiAdapterGroup> for AdapterAddress {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WifiAdapterInput<'_>, _clock: Clock) -> Presence {
        match input.adapter.link_state {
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
        _input: WifiAdapterInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WifiIndicatorMessage> {
        IconGlyph::from(
            InterfaceAddressIndicator {
                family: self.family,
            }
            .glyph(),
        )
        .view(config.theme.font.icon_size_px, text_color)
    }
}
