use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
    NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_ethernet_port;
use sottomano_system_readings::{
    network_connectivity::{
        ethernet_connection::{ConnectionProfile, Port, PortLink},
        network_manager_proxies::LinkPhase,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::ethernet_port::EthernetPortRowFromParent;
use crate::network_menu::{
    discovery_freshness::DiscoveryFreshness, interface_address_sections::link_stats_rows,
};

fn link_detail_section(port: &Port) -> SectionBody {
    let PortLink::Up(link) = &port.link else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the link is down".into()),
        };
    };
    let profile_row = match &link.connection {
        ConnectionProfile::Named(profile) => {
            Some(LabeledValue::new("Network Profile", profile.as_str()))
        }
        ConnectionProfile::Unassigned => None,
    };
    SectionBody::from(dictionary_table(profile_row.into_iter().chain(
        link_stats_rows("Link Speed", link.speed, link.mtu, link.fault_counters),
    )))
}

pub struct PortConnection {
    pub system_bus: BusLink<SystemBus>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum PortConnectionMessage {
    Toggle(String),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PortConnectionMessage {
    fn from(message: NodeStateMessage) -> Self {
        PortConnectionMessage::State(message)
    }
}

impl PortConnection {
    pub const NAME: &str = "Connection";
}

impl PanelNode for PortConnection {
    type Message = PortConnectionMessage;
    type FromParent<'parent> = EthernetPortRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, PortConnectionMessage> {
        let row_input = from_parent;
        let link_state = row_input.port.link_state;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match link_state {
                    LinkPhase::Up => "disconnect this Ethernet port",
                    LinkPhase::Switching | LinkPhase::Down => "connect this Ethernet port",
                }
                .into(),
                response: GestureResponse::Switches {
                    position: link_state.into(),
                    message: PortConnectionMessage::Toggle(row_input.port.name.clone()),
                },
            }],
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PortConnectionMessage> {
        fn value_view<'node>(
            config: &'node Config,
            row_input: EthernetPortRowFromParent<'node>,
            gestures: &NodeGestures<'node, PortConnectionMessage>,
        ) -> Element<'node, PortConnectionMessage> {
            DiscoveryFreshness::from(row_input.discovery)
                .value(row_input.port)
                .view(config, |_| gestures.power_glyph().view(config))
        }

        fn icon_view<'node>(
            config: &Config,
            row_input: EthernetPortRowFromParent<'_>,
        ) -> Element<'node, PortConnectionMessage> {
            let glyph = match row_input.port.link_state {
                LinkPhase::Up => Phosphor::ToggleRight(Weight::Regular),
                LinkPhase::Switching | LinkPhase::Down => Phosphor::ToggleLeft(Weight::Regular),
            };
            status_glyph(
                glyph.into(),
                StatusLook::from(row_input.port.link_state),
                config.theme.font.icon_size_px,
            )
        }

        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, from_parent))
                        .value(value_view(config, from_parent, &gestures))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![
                    icon_view(config, from_parent),
                    value_view(config, from_parent, &gestures)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent, &gestures),
        }
    }

    fn update(
        &mut self,
        message: PortConnectionMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PortConnectionMessage> {
        match message {
            PortConnectionMessage::Toggle(port_name) => {
                let BusLink::Connected(system_bus) = &self.system_bus else {
                    return NodeAction::None;
                };
                logged_failure_task(
                    format!("toggle Ethernet port {port_name}"),
                    toggle_ethernet_port(system_bus.clone(), port_name),
                )
                .into()
            }
            PortConnectionMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }
}

impl CardedNode for PortConnection {
    fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let row_input = from_parent;
        let sections = [
            row_input.discovery.titled_section("Port", |_| {
                SectionBody::from(dictionary_table([
                    LabeledValue::new("Port", row_input.port.name.as_str()),
                    LabeledValue::new("Connection", row_input.port.link_state.label()),
                ]))
            }),
            row_input.port_detail_section(link_detail_section),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
