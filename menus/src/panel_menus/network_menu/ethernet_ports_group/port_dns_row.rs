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
        network_menu::interface_address_sections::{InterfaceDnsIndicator, dns_server_sections},
    },
};

impl EthernetPortsGroup {
    pub(super) fn port_dns_rows<'view>(
        &'view self,
        port_state: &'view PortState,
    ) -> Vec<GroupIndicator<'view>> {
        if port_state.link_state != LinkPhase::Up {
            return Vec::new();
        }
        vec![
            InterfaceDnsIndicator::indicator()
                .with_hover_card(Box::new(move |_| self.interface_dns_hover_card(port_state))),
        ]
    }

    fn interface_dns_hover_card(&self, port_state: &PortState) -> Vec<Section> {
        self.port_detail_sections(&port_state.name, |port| {
            let PortLink::Up(link) = &port.link else {
                return Vec::new();
            };
            dns_server_sections(&link.dns)
        })
    }
}

pub struct PortDnsRow<'model> {
    pub group: EthernetPortNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for PortDnsRow<'model> {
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
