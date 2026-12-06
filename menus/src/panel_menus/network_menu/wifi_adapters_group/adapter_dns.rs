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
        interface_address_sections::{InterfaceDnsIndicator, dns_server_sections},
        wifi_adapters_group::{Wifi, WifiDetails},
    },
};

pub struct AdapterDns<'model> {
    pub wifi_adapters: &'model WifiAdaptersGroup,
    pub adapter: &'model WifiAdapter,
}

impl<'model> PanelNode<'model> for AdapterDns<'model> {
    type Message = WifiAdaptersMessage;
    type Interaction = WifiAdaptersInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(InterfaceDnsIndicator::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(InterfaceDnsIndicator::GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        self.wifi_adapters
            .adapter_detail_sections(&self.adapter.device, |details| {
                let AdapterAddressing::Addressed(addressing) = &details.addressing else {
                    return Vec::new();
                };
                dns_server_sections(&addressing.dns)
            })
            .into_iter()
            .map(ErasedNode::from)
            .chain([SharedSource::listed(
                WifiDetails::NAME,
                details_card_sources,
            )])
            .collect()
    }
}

impl<'model> Indicator<'model> for AdapterDns<'model> {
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
