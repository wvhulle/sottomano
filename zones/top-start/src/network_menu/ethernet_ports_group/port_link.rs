use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::superscripted,
    node_tree::{ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        ethernet_connection::{EthernetDetailsSource, Port, PortLink as PortLinkState, PortState},
        interface_bus_attachment::{AdapterIdentity, InterfaceAttachment},
    },
};
use sottomano_toml_config::Config;

use super::ethernet_port::{EthernetIndicatorMessage, EthernetPortGroup, EthernetPortInput};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortMarking {
    UniqueAttachment,
    SharedAttachment { ordinal: u8 },
}

pub fn port_marking(ports: &[PortState], port: &PortState) -> PortMarking {
    let same_attachment: Vec<&PortState> = ports
        .iter()
        .filter(|sibling| sibling.attachment == port.attachment)
        .collect();
    if same_attachment.len() < 2 {
        return PortMarking::UniqueAttachment;
    }
    let Some(position) = same_attachment
        .iter()
        .position(|sibling| sibling.name == port.name)
    else {
        return PortMarking::UniqueAttachment;
    };
    PortMarking::SharedAttachment {
        ordinal: u8::try_from(position + 1).expect("fewer than 255 ports share an attachment"),
    }
}

fn attachment_description(attachment: InterfaceAttachment) -> &'static str {
    match attachment {
        InterfaceAttachment::BuiltIn => "built-in",
        InterfaceAttachment::Usb => "USB adapter",
    }
}

fn port_identity_section(port: &Port) -> SectionBody {
    match &port.link {
        PortLinkState::Up(link) => SectionBody::from(dictionary_table([LabeledValue::new(
            "MAC Address",
            link.mac.as_str(),
        )])),
        PortLinkState::Down => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the link is down".into()),
        },
    }
}

fn port_adapter(input: EthernetPortInput<'_>) -> Option<&AdapterIdentity> {
    input
        .details
        .get()?
        .ports
        .iter()
        .find(|port| port.name == input.port.name)
        .map(|port| &port.adapter)
}

fn port_hardware_section(input: EthernetPortInput<'_>) -> SectionBody {
    match port_adapter(input) {
        Some(AdapterIdentity::Identified(adapter)) => SectionBody::from(adapter),
        Some(AdapterIdentity::Virtual) | None => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("a virtual adapter".into()),
        },
    }
}

pub struct PortLink {
    pub state: ChildState,
    pub sections: BTreeMap<PortLinkSection, SectionNode<PortLink>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortLinkSection {
    Port,
    Identity,
    Hardware,
}

impl Default for PortLink {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    PortLinkSection::Port,
                    SectionNode::<PortLink>::listed("Port", |_node, input, _config, _clock| {
                        input.discovery.section(|_| {
                            SectionBody::from(dictionary_table([
                                LabeledValue::new("Port", input.port.name.as_str()),
                                LabeledValue::new(
                                    "Attachment",
                                    attachment_description(input.port.attachment),
                                ),
                                LabeledValue::new("Connection", input.port.link_state.label()),
                            ]))
                        })
                    }),
                ),
                (
                    PortLinkSection::Identity,
                    SectionNode::<PortLink>::listed(
                        EthernetDetailsSource::NAME,
                        |_node, input, _config, _clock| {
                            input.port_detail_section(port_identity_section)
                        },
                    ),
                ),
                (
                    PortLinkSection::Hardware,
                    SectionNode::<PortLink> {
                        title: "Hardware",
                        presence: |_node, input| match port_adapter(input) {
                            Some(AdapterIdentity::Identified(_)) => Presence::Listed,
                            Some(AdapterIdentity::Virtual) | None => Presence::Unlisted,
                        },
                        draw: |_node, input, _config, _clock| {
                            input.details.section(|_| port_hardware_section(input))
                        },
                    },
                ),
            ]),
        }
    }
}

impl Display for PortLink {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Link")
    }
}

impl Index<PortLinkSection> for PortLink {
    type Output = SectionNode<PortLink>;

    fn index(&self, section: PortLinkSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for PortLink {
    type ChildKey = PortLinkSection;
    type Child = SectionNode<PortLink>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = EthernetPortInput<'parent>;
    type Message = EthernetIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = PortLinkSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<EthernetPortGroup> for PortLink {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Network(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: EthernetPortInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, EthernetIndicatorMessage> {
        let glyph = match input.port.attachment {
            InterfaceAttachment::BuiltIn => self.node_glyph(),
            InterfaceAttachment::Usb => Phosphor::Usb(Weight::Regular).into(),
        };
        let icon = status_glyph(
            glyph,
            StatusLook::from(input.port.link_state),
            config.theme.font.icon_size_px,
        );
        match input.marking {
            PortMarking::UniqueAttachment => icon,
            PortMarking::SharedAttachment { ordinal } => superscripted(
                config,
                icon,
                ordinal.to_string(),
                StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            ),
        }
    }
}
