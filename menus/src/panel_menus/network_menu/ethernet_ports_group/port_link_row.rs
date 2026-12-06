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
    ethernet_connection::{EthernetDetails, Port, PortLink, PortState},
    interface_bus_attachment::{AdapterIdentity, InterfaceAttachment},
};

use super::{EthernetPortNode, EthernetPortsGroup};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::IdentityOrdinal,
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortMarking {
    UniqueAttachment,
    SharedAttachment { ordinal: u8 },
}

pub struct PortLinkIndicator<'view> {
    pub port_state: &'view PortState,
    pub marking: PortMarking,
}

fn attachment_description(attachment: InterfaceAttachment) -> &'static str {
    match attachment {
        InterfaceAttachment::BuiltIn => "built-in",
        InterfaceAttachment::Usb => "USB adapter",
    }
}

impl<'view> PortLinkIndicator<'view> {
    #[must_use]
    pub fn indicator(self) -> GroupIndicator<'view> {
        let icon = match self.port_state.attachment {
            InterfaceAttachment::BuiltIn => Phosphor::Network(Weight::Regular).into(),
            InterfaceAttachment::Usb => Phosphor::Usb(Weight::Regular).into(),
        };
        let ordinal = match self.marking {
            PortMarking::UniqueAttachment => IdentityOrdinal::Unnumbered,
            PortMarking::SharedAttachment { ordinal } => IdentityOrdinal::Numbered(ordinal),
        };
        GroupIndicator::glyph_only("Link", icon)
            .with_status_look(StatusLook::from(self.port_state.link_state))
            .with_ordinal(ordinal)
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    #[must_use]
    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Port",
            dictionary_table([
                LabeledValue::new("Port", self.port_state.name.as_str()),
                LabeledValue::new(
                    "Attachment",
                    attachment_description(self.port_state.attachment),
                ),
                LabeledValue::new("Connection", self.port_state.link_state.label()),
            ]),
        )]
    }
}

pub fn port_identity_sections(port: &Port) -> Vec<Section> {
    let mut sections = Vec::new();
    if let PortLink::Up(link) = &port.link {
        sections.push(Section::new(
            "Address",
            dictionary_table([LabeledValue::new("MAC Address", link.mac.as_str())]),
        ));
    }
    if let AdapterIdentity::Identified(adapter) = &port.adapter {
        sections.push(Section::from(adapter));
    }
    sections
}

impl EthernetPortsGroup {
    pub(super) fn port_link_row<'view>(
        &'view self,
        port_state: &'view PortState,
    ) -> GroupIndicator<'view> {
        PortLinkIndicator {
            port_state,
            marking: self.port_marking(port_state),
        }
        .indicator()
        .with_hover_card(Box::new(move |_| self.port_link_hover_card(port_state)))
        .with_section_source::<EthernetDetails>(super::details_card_sources)
    }

    fn port_link_hover_card(&self, port_state: &PortState) -> Vec<Section> {
        let link_indicator = PortLinkIndicator {
            port_state,
            marking: self.port_marking(port_state),
        };
        let mut sections = self.ethernet.hover_card_with(link_indicator.hover_card());
        sections.extend(self.port_detail_sections(&port_state.name, port_identity_sections));
        sections
    }
}

pub struct PortLinkRow<'model> {
    pub group: EthernetPortNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for PortLinkRow<'model> {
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
