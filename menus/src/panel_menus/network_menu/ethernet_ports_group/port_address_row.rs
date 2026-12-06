use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::{Section, hover_card_source_delivery::HoverCard},
};
use sottomano_system_readings::network_connectivity::{
    ethernet_connection::{PortLink, PortState},
    network_manager_proxies::LinkPhase,
};

use super::{EthernetPortNode, EthernetPortsGroup};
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

impl EthernetPortsGroup {
    pub(super) fn port_address_rows<'view>(
        &'view self,
        port_state: &'view PortState,
    ) -> Vec<GroupIndicator<'view>> {
        if port_state.link_state != LinkPhase::Up {
            return Vec::new();
        }
        [AddressFamily::Ipv4, AddressFamily::Ipv6]
            .map(|family| {
                InterfaceAddressIndicator { family }
                    .indicator()
                    .with_hover_card(Box::new(move |_| {
                        self.interface_address_hover_card(port_state, family)
                    }))
            })
            .into()
    }

    fn interface_address_hover_card(
        &self,
        port_state: &PortState,
        family: AddressFamily,
    ) -> Vec<Section> {
        let address_details = self.port_detail_sections(&port_state.name, |port| {
            let PortLink::Up(link) = &port.link else {
                return Vec::new();
            };
            family_address_sections(family, &link.ipv4, &link.ipv6)
        });
        let router_details = self.gateway_latencies.sections_described_by(|latencies| {
            family_router_sections(latencies, &port_state.name, family)
        });
        address_details.into_iter().chain(router_details).collect()
    }
}

pub struct PortAddressRow<'model> {
    pub group: EthernetPortNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for PortAddressRow<'model> {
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
