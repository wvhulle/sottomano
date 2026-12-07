use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_ethernet_port;
use sottomano_system_readings::network_connectivity::{
    ethernet_connection::{ConnectionProfile, Port, PortLink},
    network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::Config;

use super::ethernet_port::{EthernetPortReadings, EthernetRowInput};
use crate::{
    group_indicators::node_tree::{
        GestureResponse, IndicatorState, NodeAction, NodeGesture, NodeGestures, NodePlace,
        NodeStateMessage, PanelItem, PanelNode,
    },
    top_start_zone::network_menu::interface_address_sections::link_stats_section,
};

fn link_detail_sections(port: &Port) -> Vec<Section> {
    let PortLink::Up(link) = &port.link else {
        return Vec::new();
    };
    let profile_section = match &link.connection {
        ConnectionProfile::Named(profile) => vec![Section::new(
            "Profile",
            dictionary_table([LabeledValue::new("Network Profile", profile.as_str())]),
        )],
        ConnectionProfile::Unassigned => Vec::new(),
    };
    profile_section
        .into_iter()
        .chain([link_stats_section(
            "Link",
            "Link Speed",
            link.speed,
            link.mtu,
            link.fault_counters,
        )])
        .collect()
}

pub struct PortConnection {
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

    pub fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    pub fn sections(&self, readings: &EthernetPortReadings) -> Vec<Section> {
        [Section::new(
            "Port",
            dictionary_table([
                LabeledValue::new("Port", readings.port.name.as_str()),
                LabeledValue::new("Connection", readings.port.link_state.label()),
            ]),
        )]
        .into_iter()
        .chain(readings.port_detail_sections(link_detail_sections))
        .collect()
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        readings: &EthernetPortReadings,
    ) -> Element<'node, PortConnectionMessage> {
        let glyph = match readings.port.link_state {
            LinkPhase::Up => Phosphor::ToggleRight(Weight::Regular),
            LinkPhase::Switching | LinkPhase::Down => Phosphor::ToggleLeft(Weight::Regular),
        };
        status_glyph(
            glyph.into(),
            StatusLook::from(readings.port.link_state),
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node EthernetPortReadings,
        gestures: &NodeGestures<'node, PortConnectionMessage>,
    ) -> Element<'node, PortConnectionMessage> {
        readings
            .freshness
            .value(&readings.port)
            .view(config, |_| gestures.power_glyph().view(config))
    }
}

impl PanelNode for PortConnection {
    type Message = PortConnectionMessage;
    type Input<'input> = EthernetRowInput<'input>;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: EthernetRowInput<'node>,
    ) -> NodeGestures<'node, PortConnectionMessage> {
        let readings = input.readings;
        let link_state = readings.port.link_state;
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
                    message: PortConnectionMessage::Toggle(readings.port.name.clone()),
                },
            }],
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: EthernetRowInput<'node>,
    ) -> Element<'node, PortConnectionMessage> {
        let gestures = self.gestures(config, input);
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config, input.readings))
                        .value(self.value_view(config, input.readings, &gestures))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(
                row![
                    self.icon_view(config, input.readings),
                    self.value_view(config, input.readings, &gestures)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.readings, &gestures),
        }
    }

    fn update(
        &mut self,
        message: PortConnectionMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<PortConnectionMessage> {
        match message {
            PortConnectionMessage::Toggle(port_name) => {
                logged_failure_task(format!("toggle Ethernet port {port_name}"), async move {
                    toggle_ethernet_port(&port_name).await
                })
                .into()
            }
            PortConnectionMessage::State(message) => self.state.update(message).into(),
        }
    }
}
