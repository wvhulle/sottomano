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
        network_menu::interface_address_sections::{InterfaceDnsIndicator, dns_server_sections},
    },
};

impl WifiAdaptersGroup {
    pub(super) fn adapter_dns_rows<'view>(
        &'view self,
        adapter: &'view WifiAdapter,
    ) -> Vec<GroupIndicator<'view>> {
        if adapter.link_state != LinkPhase::Up {
            return Vec::new();
        }
        vec![
            InterfaceDnsIndicator::indicator()
                .with_hover_card(Box::new(move |_| self.adapter_dns_hover_card(adapter))),
        ]
    }

    fn adapter_dns_hover_card(&self, adapter: &WifiAdapter) -> Vec<Section> {
        self.adapter_detail_sections(&adapter.device, |details| {
            let AdapterAddressing::Addressed(addressing) = &details.addressing else {
                return Vec::new();
            };
            dns_server_sections(&addressing.dns)
        })
    }
}

pub struct AdapterDnsRow<'model> {
    pub group: WifiAdapterNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for AdapterDnsRow<'model> {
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
