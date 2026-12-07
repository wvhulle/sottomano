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
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_wifi_adapter;
use sottomano_system_readings::network_connectivity::{
    network_manager_proxies::{LinkPhase, RadioPower},
    wifi_connection::{AdapterAddressing, WifiAdapterDetails},
};
use sottomano_toml_config::Config;

use super::wifi_adapter::WifiAdapterReadings;
use crate::{
    group_indicators::node_tree::{
        GestureResponse, HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGesture,
        NodeGestures, NodePlace, NodeStateMessage, PanelItem, PanelNode, PlacedReading, Presence,
    },
    top_start_zone::network_menu::interface_address_sections::link_stats_section,
};

fn adapter_radio_stats_sections(details: &WifiAdapterDetails) -> Vec<Section> {
    let AdapterAddressing::Addressed(addressing) = &details.addressing else {
        return Vec::new();
    };
    vec![link_stats_section(
        "Radio",
        "Radio Speed",
        addressing.bitrate,
        addressing.mtu,
        addressing.fault_counters,
    )]
}

pub struct AdapterConnection {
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

    pub fn presence(&self, readings: &WifiAdapterReadings) -> Presence {
        match readings.radio_power {
            RadioPower::On => Presence::Listed,
            RadioPower::Off => Presence::Unlisted,
        }
    }
}

impl PanelNode for AdapterConnection {
    type Message = AdapterConnectionMessage;
    type Input<'input> = PlacedReading<'input, WifiAdapterReadings>;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: PlacedReading<'node, WifiAdapterReadings>,
    ) -> NodeGestures<'node, AdapterConnectionMessage> {
        let readings = input.reading;
        let link_state = readings.adapter.link_state;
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
                    message: AdapterConnectionMessage::Toggle(readings.adapter.device.clone()),
                },
            }],
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, WifiAdapterReadings>,
    ) -> Element<'node, AdapterConnectionMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node WifiAdapterReadings,
            gestures: &NodeGestures<'node, AdapterConnectionMessage>,
        ) -> Element<'node, AdapterConnectionMessage> {
            readings
                .freshness
                .value(&readings.adapter)
                .view(config, |_| gestures.power_glyph().view(config))
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &WifiAdapterReadings,
        ) -> Element<'node, AdapterConnectionMessage> {
            let glyph = match readings.adapter.link_state {
                LinkPhase::Up => Phosphor::ToggleRight(Weight::Regular),
                LinkPhase::Switching | LinkPhase::Down => Phosphor::ToggleLeft(Weight::Regular),
            };
            status_glyph(
                glyph.into(),
                StatusLook::from(readings.adapter.link_state),
                config.theme.font.icon_size_px,
            )
        }

        let gestures = self.gestures(config, input);
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, input.reading))
                        .value(value_view(config, input.reading, &gestures))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(
                row![
                    icon_view(config, input.reading),
                    value_view(config, input.reading, &gestures)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading, &gestures),
        }
    }

    fn update(
        &mut self,
        message: AdapterConnectionMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<AdapterConnectionMessage> {
        match message {
            AdapterConnectionMessage::Toggle(adapter_device) => logged_failure_task(
                format!("toggle Wi-Fi adapter {adapter_device}"),
                async move { toggle_wifi_adapter(&adapter_device).await },
            )
            .into(),
            AdapterConnectionMessage::State(message) => self.state.update(message),
        }
    }
}

impl HoverCarded for AdapterConnection {
    type CardInput<'input> = PlacedReading<'input, WifiAdapterReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            [Section::new(
                "Adapter",
                dictionary_table([
                    LabeledValue::new("Interface Name", readings.adapter.device.as_str()),
                    LabeledValue::new("Connection", readings.adapter.link_state.label()),
                ]),
            )]
            .into_iter()
            .chain(readings.adapter_detail_sections(adapter_radio_stats_sections))
            .collect()
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
