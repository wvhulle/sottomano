use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
    NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode, Presence,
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
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_wifi_adapter;
use sottomano_system_readings::{
    network_connectivity::{
        network_manager_proxies::{LinkPhase, RadioPower},
        wifi_connection::{AdapterAddressing, WifiAdapterDetails},
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::wifi_adapter::WifiAdapterRowFromParent;
use crate::network_menu::{
    discovery_freshness::DiscoveryFreshness, interface_address_sections::link_stats_rows,
};

fn adapter_radio_stats_section(details: &WifiAdapterDetails) -> SectionBody {
    let AdapterAddressing::Addressed(addressing) = &details.addressing else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the adapter is disconnected".into()),
        };
    };
    SectionBody::from(dictionary_table(link_stats_rows(
        "Radio Speed",
        addressing.bitrate,
        addressing.mtu,
        addressing.fault_counters,
    )))
}

pub struct AdapterConnection {
    pub system_bus: BusLink<SystemBus>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum AdapterConnectionMessage {
    Toggle(String),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AdapterConnectionMessage {
    fn from(message: NodeStateMessage) -> Self {
        AdapterConnectionMessage::State(message)
    }
}

impl AdapterConnection {
    pub const NAME: &str = "Connection";

    pub fn presence(row_input: WifiAdapterRowFromParent<'_>) -> Presence {
        match row_input.radio_power {
            RadioPower::On => Presence::Listed,
            RadioPower::Off => Presence::Unlisted,
        }
    }
}

impl PanelNode for AdapterConnection {
    type Message = AdapterConnectionMessage;
    type FromParent<'parent> = WifiAdapterRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, AdapterConnectionMessage> {
        let row_input = from_parent;
        let link_state = row_input.adapter.link_state;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match link_state {
                    LinkPhase::Up => "disconnect this Wi-Fi adapter",
                    LinkPhase::Switching | LinkPhase::Down => "connect this Wi-Fi adapter",
                }
                .into(),
                response: GestureResponse::Switches {
                    position: link_state.into(),
                    message: AdapterConnectionMessage::Toggle(row_input.adapter.device.clone()),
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
    ) -> Element<'node, AdapterConnectionMessage> {
        fn value_view<'node>(
            config: &'node Config,
            row_input: WifiAdapterRowFromParent<'node>,
            gestures: &NodeGestures<'node, AdapterConnectionMessage>,
        ) -> Element<'node, AdapterConnectionMessage> {
            DiscoveryFreshness::from(row_input.discovery)
                .value(row_input.adapter)
                .view(config, |_| gestures.power_glyph().view(config))
        }

        fn icon_view<'node>(
            config: &Config,
            row_input: WifiAdapterRowFromParent<'_>,
        ) -> Element<'node, AdapterConnectionMessage> {
            let glyph = match row_input.adapter.link_state {
                LinkPhase::Up => Phosphor::ToggleRight(Weight::Regular),
                LinkPhase::Switching | LinkPhase::Down => Phosphor::ToggleLeft(Weight::Regular),
            };
            status_glyph(
                glyph.into(),
                StatusLook::from(row_input.adapter.link_state),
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
        message: AdapterConnectionMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<AdapterConnectionMessage> {
        match message {
            AdapterConnectionMessage::Toggle(adapter_device) => {
                let BusLink::Connected(system_bus) = &self.system_bus else {
                    return NodeAction::None;
                };
                logged_failure_task(
                    format!("toggle Wi-Fi adapter {adapter_device}"),
                    toggle_wifi_adapter(system_bus.clone(), adapter_device),
                )
                .into()
            }
            AdapterConnectionMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }
}

impl CardedNode for AdapterConnection {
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
            row_input.discovery.titled_section("Adapter", |_| {
                SectionBody::from(dictionary_table([
                    LabeledValue::new("Interface Name", row_input.adapter.device.as_str()),
                    LabeledValue::new("Connection", row_input.adapter.link_state.label()),
                ]))
            }),
            row_input.adapter_detail_section(adapter_radio_stats_section),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
