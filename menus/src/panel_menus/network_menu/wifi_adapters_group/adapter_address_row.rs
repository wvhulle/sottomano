use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::{Section, hover_card_source_delivery::HoverCard},
};
use sottomano_system_readings::network_connectivity::{
    network_manager_proxies::LinkPhase,
    wifi_connection::{AdapterAddressing, WifiAdapter},
};

use super::{WifiAdapterNode, WifiAdaptersGroup};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        network_menu::interface_address_sections::{
            AddressFamily, InterfaceAddressIndicator, family_address_sections,
            family_router_sections,
        },
    },
};

impl WifiAdaptersGroup {
    pub(super) fn adapter_address_rows<'view>(
        &'view self,
        adapter: &'view WifiAdapter,
    ) -> Vec<GroupIndicator<'view>> {
        if adapter.link_state != LinkPhase::Up {
            return Vec::new();
        }
        [AddressFamily::Ipv4, AddressFamily::Ipv6]
            .map(|family| {
                InterfaceAddressIndicator { family }
                    .indicator()
                    .with_hover_card(Box::new(move |_| {
                        self.adapter_address_hover_card(adapter, family)
                    }))
            })
            .into()
    }

    fn adapter_address_hover_card(
        &self,
        adapter: &WifiAdapter,
        family: AddressFamily,
    ) -> Vec<Section> {
        let address_details = self.adapter_detail_sections(&adapter.device, |details| {
            let AdapterAddressing::Addressed(addressing) = &details.addressing else {
                return Vec::new();
            };
            family_address_sections(family, &addressing.ipv4, &addressing.ipv6)
        });
        let router_details = self.gateway_latencies.sections_described_by(|latencies| {
            family_router_sections(latencies, &adapter.device, family)
        });
        address_details.into_iter().chain(router_details).collect()
    }
}

pub struct AdapterAddressRow<'model> {
    pub group: WifiAdapterNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for AdapterAddressRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
