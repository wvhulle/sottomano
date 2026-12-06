use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::network_connectivity::{
    ethernet_connection::{ConnectionProfile, Link, PortLink, PortState},
    network_manager_proxies::LinkPhase,
};

use super::{EthernetPortNode, EthernetPortsGroup, EthernetPortsInteraction};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        network_menu::interface_address_sections::link_stats_section,
    },
};
pub struct PortConnectionSwitch<'view> {
    pub port_state: &'view PortState,
}

impl PortConnectionSwitch<'_> {
    #[must_use]
    pub fn press_does(&self) -> &'static str {
        if self.port_state.link_state == LinkPhase::Up {
            "disconnect this Ethernet port"
        } else {
            "connect this Ethernet port"
        }
    }
}

impl<'view> PortConnectionSwitch<'view> {
    #[must_use]
    pub fn indicator(self) -> GroupIndicator<'view> {
        let icon = if self.port_state.link_state == LinkPhase::Up {
            Phosphor::ToggleRight(Weight::Regular).into()
        } else {
            Phosphor::ToggleLeft(Weight::Regular).into()
        };
        GroupIndicator::glyph_only("Connection", icon)
            .with_status_look(StatusLook::from(self.port_state.link_state))
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    #[must_use]
    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Port",
            dictionary_table([
                LabeledValue::new("Port", self.port_state.name.as_str()),
                LabeledValue::new("Connection", self.port_state.link_state.label()),
            ]),
        )]
    }
}

pub fn link_detail_sections(link: &Link) -> Vec<Section> {
    let mut sections = Vec::new();
    if let ConnectionProfile::Named(profile) = &link.connection {
        sections.push(Section::new(
            "Profile",
            dictionary_table([LabeledValue::new("Network Profile", profile.as_str())]),
        ));
    }
    sections.push(link_stats_section(
        "Link",
        "Link Speed",
        link.speed,
        link.mtu,
        link.fault_counters,
    ));
    sections
}

impl EthernetPortsGroup {
    pub(super) fn port_connection_row<'view>(
        &'view self,
        port_state: &'view PortState,
    ) -> GroupIndicator<'view> {
        let connection_switch = PortConnectionSwitch { port_state };
        let connection_press_does = connection_switch.press_does();
        connection_switch
            .indicator()
            .on_switch_press(
                port_state.link_state,
                connection_press_does,
                EthernetPortsInteraction::TogglePort(port_state.name.clone()),
            )
            .with_hover_card(Box::new(move |_| {
                self.port_connection_hover_card(port_state)
            }))
    }

    fn port_connection_hover_card(&self, port_state: &PortState) -> Vec<Section> {
        let link_details = self.port_detail_sections(&port_state.name, |port| {
            let PortLink::Up(link) = &port.link else {
                return Vec::new();
            };
            link_detail_sections(link)
        });
        let mut sections = self
            .ethernet
            .hover_card_with(PortConnectionSwitch { port_state }.hover_card());
        sections.extend(link_details);
        sections
    }
}

pub struct PortConnectionRow<'model> {
    pub group: EthernetPortNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for PortConnectionRow<'model> {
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
