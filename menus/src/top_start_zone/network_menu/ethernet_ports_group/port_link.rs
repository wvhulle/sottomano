use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::network_connectivity::{
    ethernet_connection::{Port, PortLink as PortLinkState, PortState},
    interface_bus_attachment::{AdapterIdentity, InterfaceAttachment},
};
use sottomano_toml_config::Config;

use super::ethernet_port::EthernetPortReadings;
use crate::group_indicators::{
    indicator_drawing::superscripted,
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelItem,
        PanelNode, PlacedReading,
    },
};

pub(super) const LINK_NAME: &str = "Link";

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

fn port_identity_sections(port: &Port) -> Vec<Section> {
    let mac_section = match &port.link {
        PortLinkState::Up(link) => vec![Section::new(
            "Address",
            dictionary_table([LabeledValue::new("MAC Address", link.mac.as_str())]),
        )],
        PortLinkState::Down => Vec::new(),
    };
    let identity_section = match &port.adapter {
        AdapterIdentity::Identified(adapter) => vec![Section::from(adapter)],
        AdapterIdentity::Virtual => Vec::new(),
    };
    mac_section.into_iter().chain(identity_section).collect()
}

pub struct PortLink {
    pub state: IndicatorState,
}

impl PortLink {}

impl PortLink {
    pub fn icon_view<'node>(
        config: &Config,
        readings: &EthernetPortReadings,
    ) -> Element<'node, NodeStateMessage> {
        let glyph = match readings.port.attachment {
            InterfaceAttachment::BuiltIn => Phosphor::Network(Weight::Regular),
            InterfaceAttachment::Usb => Phosphor::Usb(Weight::Regular),
        };
        let icon = status_glyph(
            glyph.into(),
            StatusLook::from(readings.port.link_state),
            config.theme.font.icon_size_px,
        );
        match readings.marking {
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

impl PanelNode for PortLink {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, EthernetPortReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, EthernetPortReadings>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| Self::icon_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => {
                PanelItem::new(Self::icon_view(config, input.reading)).view(&self.state, config)
            }
            NodePlace::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for PortLink {
    type CardInput<'input> = PlacedReading<'input, EthernetPortReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(LINK_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            let port = &readings.port;
            [Section::new(
                "Port",
                dictionary_table([
                    LabeledValue::new("Port", port.name.as_str()),
                    LabeledValue::new("Attachment", attachment_description(port.attachment)),
                    LabeledValue::new("Connection", port.link_state.label()),
                ]),
            )]
            .into_iter()
            .chain(readings.port_detail_sections(port_identity_sections))
            .collect()
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
