use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::{
        ethernet_connection::{EthernetDetails, Port, PortLink, PortState},
        interface_bus_attachment::{AdapterIdentity, InterfaceAttachment},
    },
};
use sottomano_toml_config::Config;

use super::{
    EthernetPortsGroup, EthernetPortsInteraction, EthernetPortsMessage, details_card_sources,
};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IdentityOrdinal, NodeIcon},
        panel_node::{ErasedNode, Held, Indicator, PanelNode, SharedSource},
    },
    panel_menus::network_menu::ethernet_ports_group::Ethernet,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortMarking {
    UniqueAttachment,
    SharedAttachment { ordinal: u8 },
}

pub struct PortLinkIndicator<'view> {
    pub port_state: &'view PortState,
}

fn attachment_description(attachment: InterfaceAttachment) -> &'static str {
    match attachment {
        InterfaceAttachment::BuiltIn => "built-in",
        InterfaceAttachment::Usb => "USB adapter",
    }
}

impl PortLinkIndicator<'_> {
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

pub struct EthernetPortLink<'model> {
    pub ethernet_ports: &'model EthernetPortsGroup,
    pub port_state: &'model PortState,
}

impl<'model> PanelNode<'model> for EthernetPortLink<'model> {
    type Message = EthernetPortsMessage;
    type Interaction = EthernetPortsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed("Link")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.port_state.attachment {
            InterfaceAttachment::BuiltIn => Phosphor::Network(Weight::Regular).into(),
            InterfaceAttachment::Usb => Phosphor::Usb(Weight::Regular).into(),
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let link_indicator = PortLinkIndicator {
            port_state: self.port_state,
        };
        self.ethernet_ports
            .ethernet
            .hover_card_with(link_indicator.hover_card())
            .into_iter()
            .chain(
                self.ethernet_ports
                    .port_detail_sections(&self.port_state.name, port_identity_sections),
            )
            .map(ErasedNode::from)
            .chain([SharedSource::listed(
                EthernetDetails::NAME,
                details_card_sources,
            )])
            .collect()
    }
}

impl<'model> Indicator<'model> for EthernetPortLink<'model> {
    type Reading = Ethernet;

    fn reading(&self) -> Held<'model, Ethernet> {
        Held::from(&self.ethernet_ports.ethernet)
    }

    fn alert(
        &self,
        _ethernet: &'model Ethernet,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new("Link", StatusLook::from(self.port_state.link_state))
    }

    fn ordinal(&self) -> IdentityOrdinal {
        match self.ethernet_ports.port_marking(self.port_state) {
            PortMarking::UniqueAttachment => IdentityOrdinal::Unnumbered,
            PortMarking::SharedAttachment { ordinal } => IdentityOrdinal::Numbered(ordinal),
        }
    }
}
