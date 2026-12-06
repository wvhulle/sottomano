use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_identity::NodeName};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::{
        ethernet_connection::{PortLink, PortState},
        network_manager_proxies::LinkPhase,
    },
};
use sottomano_toml_config::Config;

use super::{
    EthernetPortsGroup, EthernetPortsInteraction, EthernetPortsMessage, details_card_sources,
};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Presence, SharedSource},
    },
    panel_menus::network_menu::{
        ethernet_ports_group::{Ethernet, EthernetDetails},
        interface_address_sections::{
            AddressFamily, InterfaceAddressIndicator, family_address_sections,
            family_router_sections,
        },
    },
};

pub struct PortAddress<'model> {
    pub ethernet_ports: &'model EthernetPortsGroup,
    pub port_state: &'model PortState,
    pub family: AddressFamily,
}

impl<'model> PanelNode<'model> for PortAddress<'model> {
    type Message = EthernetPortsMessage;
    type Interaction = EthernetPortsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(self.family.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            InterfaceAddressIndicator {
                family: self.family,
            }
            .glyph()
            .into(),
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let family = self.family;
        let port_name = &self.port_state.name;
        self.ethernet_ports
            .port_detail_sections(port_name, |port| {
                let PortLink::Up(link) = &port.link else {
                    return Vec::new();
                };
                family_address_sections(family, &link.ipv4, &link.ipv6)
            })
            .into_iter()
            .chain(
                self.ethernet_ports
                    .gateway_latencies
                    .sections_described_by(|latencies| {
                        family_router_sections(latencies, port_name, family)
                    }),
            )
            .map(ErasedNode::from)
            .chain([SharedSource::listed(
                EthernetDetails::NAME,
                details_card_sources,
            )])
            .collect()
    }
}

impl<'model> Indicator<'model> for PortAddress<'model> {
    type Reading = Ethernet;

    fn reading(&self) -> Held<'model, Ethernet> {
        Held::from(&self.ethernet_ports.ethernet)
    }

    fn listed(&self, _ethernet: &'model Ethernet) -> Presence {
        if self.port_state.link_state == LinkPhase::Up {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }
}
