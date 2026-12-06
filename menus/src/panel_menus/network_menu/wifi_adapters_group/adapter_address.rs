use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_identity::NodeName};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::{
        network_manager_proxies::LinkPhase,
        wifi_connection::{AdapterAddressing, WifiAdapter},
    },
};
use sottomano_toml_config::Config;

use super::{
    WifiAdaptersGroup, WifiAdaptersInteraction, WifiAdaptersMessage, details_card_sources,
};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Presence, SharedSource},
    },
    panel_menus::network_menu::{
        interface_address_sections::{
            AddressFamily, InterfaceAddressIndicator, family_address_sections,
            family_router_sections,
        },
        wifi_adapters_group::{Wifi, WifiDetails},
    },
};

pub struct AdapterAddress<'model> {
    pub wifi_adapters: &'model WifiAdaptersGroup,
    pub adapter: &'model WifiAdapter,
    pub family: AddressFamily,
}

impl<'model> PanelNode<'model> for AdapterAddress<'model> {
    type Message = WifiAdaptersMessage;
    type Interaction = WifiAdaptersInteraction;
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
        let device = &self.adapter.device;
        self.wifi_adapters
            .adapter_detail_sections(device, |details| {
                let AdapterAddressing::Addressed(addressing) = &details.addressing else {
                    return Vec::new();
                };
                family_address_sections(family, &addressing.ipv4, &addressing.ipv6)
            })
            .into_iter()
            .chain(
                self.wifi_adapters
                    .gateway_latencies
                    .sections_described_by(|latencies| {
                        family_router_sections(latencies, device, family)
                    }),
            )
            .map(ErasedNode::from)
            .chain([SharedSource::listed(
                WifiDetails::NAME,
                details_card_sources,
            )])
            .collect()
    }
}

impl<'model> Indicator<'model> for AdapterAddress<'model> {
    type Reading = Wifi;

    fn reading(&self) -> Held<'model, Wifi> {
        Held::from(&self.wifi_adapters.wifi)
    }

    fn listed(&self, _wifi: &'model Wifi) -> Presence {
        if self.adapter.link_state == LinkPhase::Up {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }
}
