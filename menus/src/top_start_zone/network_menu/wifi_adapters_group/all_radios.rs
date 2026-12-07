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
use sottomano_system_commands::network_connectivity::network_manager_activations::toggle_wifi_radio;
use sottomano_system_readings::network_connectivity::network_manager_proxies::RadioPower;
use sottomano_toml_config::Config;

use super::wifi_adapter::WifiAdapterReadings;
use crate::group_indicators::{
    node_tree::{
        GestureResponse, HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGesture,
        NodeGestures, NodePlace, NodeStateMessage, PanelItem, PanelNode, PlacedReading,
    },
    toggle_control::SwitchPosition,
};

pub(super) const ALL_WIFI_RADIOS_NAME: &str = "All Wi-Fi radios";

pub struct AllWifiRadios {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum AllWifiRadiosMessage {
    Toggle,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AllWifiRadiosMessage {
    fn from(message: NodeStateMessage) -> Self {
        AllWifiRadiosMessage::State(message)
    }
}

impl AllWifiRadios {}

impl PanelNode for AllWifiRadios {
    type Message = AllWifiRadiosMessage;
    type Input<'input> = PlacedReading<'input, WifiAdapterReadings>;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: PlacedReading<'node, WifiAdapterReadings>,
    ) -> NodeGestures<'node, AllWifiRadiosMessage> {
        let readings = input.reading;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match readings.radio_power {
                    RadioPower::On => "turn all Wi-Fi radios off",
                    RadioPower::Off => "turn all Wi-Fi radios on",
                }
                .into(),
                response: GestureResponse::Switches {
                    position: readings.radio_power.into(),
                    message: AllWifiRadiosMessage::Toggle,
                },
            }],
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, WifiAdapterReadings>,
    ) -> Element<'node, AllWifiRadiosMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node WifiAdapterReadings,
            gestures: &NodeGestures<'node, AllWifiRadiosMessage>,
        ) -> Element<'node, AllWifiRadiosMessage> {
            readings
                .freshness
                .value(&readings.radio_power)
                .view(config, |_| gestures.power_glyph().view(config))
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &WifiAdapterReadings,
        ) -> Element<'node, AllWifiRadiosMessage> {
            let glyph = match readings.radio_power {
                RadioPower::On => Phosphor::WifiHigh(Weight::Regular),
                RadioPower::Off => Phosphor::WifiSlash(Weight::Regular),
            };
            status_glyph(
                glyph.into(),
                StatusLook::from(SwitchPosition::from(readings.radio_power)),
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
        message: AllWifiRadiosMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<AllWifiRadiosMessage> {
        match message {
            AllWifiRadiosMessage::Toggle => {
                logged_failure_task("toggle all Wi-Fi radios".to_owned(), toggle_wifi_radio())
                    .into()
            }
            AllWifiRadiosMessage::State(message) => self.state.update(message),
        }
    }
}

impl HoverCarded for AllWifiRadios {
    type CardInput<'input> = PlacedReading<'input, WifiAdapterReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(ALL_WIFI_RADIOS_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            vec![Section::new(
                "Radio power",
                dictionary_table([LabeledValue::new(
                    ALL_WIFI_RADIOS_NAME,
                    readings.radio_power.label(),
                )]),
            )]
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
