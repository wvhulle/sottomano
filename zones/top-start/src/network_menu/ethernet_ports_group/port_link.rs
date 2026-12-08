use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::superscripted,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBadge, SectionBody, SectionContent, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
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

fn port_hardware_sections(readings: &EthernetPortReadings) -> Option<Section> {
    let port = readings
        .details
        .get()?
        .ports
        .iter()
        .find(|port| port.name == readings.port.name)?;
    match &port.adapter {
        AdapterIdentity::Identified(adapter) => Some(Section {
            title: "Hardware",
            badge: SectionBadge::ShellBuilt,
            body: SectionBody::from(adapter),
        }),
        AdapterIdentity::Virtual => None,
    }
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
    type FromParent<'parent> = &'parent EthernetPortReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| Self::icon_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(Self::icon_view(config, from_parent)).view(
                &self.state,
                parent_state,
                config,
            ),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for PortLink {
    fn name(&self) -> NodeName {
        NodeName::fixed(LINK_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections: Vec<Section> = {
            let port = &readings.port;
            [Section {
                title: "Port",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(dictionary_table([
                    LabeledValue::new("Port", port.name.as_str()),
                    LabeledValue::new("Attachment", attachment_description(port.attachment)),
                    LabeledValue::new("Connection", port.link_state.label()),
                ])),
            }]
            .into_iter()
            .chain([readings.port_detail_section(port_identity_section)])
            .chain(port_hardware_sections(readings))
            .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
