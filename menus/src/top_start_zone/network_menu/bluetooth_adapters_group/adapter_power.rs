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
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_commands::network_connectivity::bluez_bluetooth_commands::toggle_adapter_power;
use sottomano_system_readings::network_connectivity::bluez_bluetooth::AdapterPower;
use sottomano_toml_config::Config;
use zbus::zvariant::OwnedObjectPath;

use super::{adapter_radio::power_description, bluetooth_adapter::BluetoothAdapterReadings};
use crate::group_indicators::{
    node_tree::{
        GestureResponse, HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGesture,
        NodeGestures, NodePlace, NodeStateMessage, PanelItem, PanelNode, PlacedReading,
    },
    toggle_control::SwitchPosition,
};

pub(super) const BLUETOOTH_POWER_NAME: &str = "Bluetooth power";

impl From<&AdapterPower> for SwitchPosition {
    fn from(adapter_power: &AdapterPower) -> Self {
        match adapter_power {
            AdapterPower::On(_) | AdapterPower::SwitchingOn => SwitchPosition::On,
            AdapterPower::Off | AdapterPower::SwitchingOff => SwitchPosition::Off,
        }
    }
}

fn power_status_look(power: &AdapterPower) -> StatusLook {
    match power {
        AdapterPower::SwitchingOn | AdapterPower::SwitchingOff => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
        AdapterPower::Off => StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        },
        AdapterPower::On(_) => StatusLook::default(),
    }
}

pub struct AdapterPowerControl {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum AdapterPowerMessage {
    Toggle(OwnedObjectPath),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for AdapterPowerMessage {
    fn from(message: NodeStateMessage) -> Self {
        AdapterPowerMessage::State(message)
    }
}

impl AdapterPowerControl {}

impl PanelNode for AdapterPowerControl {
    type Message = AdapterPowerMessage;
    type Input<'input> = PlacedReading<'input, BluetoothAdapterReadings>;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: PlacedReading<'node, BluetoothAdapterReadings>,
    ) -> NodeGestures<'node, AdapterPowerMessage> {
        let readings = input.reading;
        let power = &readings.adapter.power;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match power {
                    AdapterPower::On(_) | AdapterPower::SwitchingOn => {
                        "turn this Bluetooth adapter off"
                    }
                    AdapterPower::Off | AdapterPower::SwitchingOff => {
                        "turn this Bluetooth adapter on"
                    }
                }
                .into(),
                response: GestureResponse::Switches {
                    position: SwitchPosition::from(power),
                    message: AdapterPowerMessage::Toggle(readings.adapter.object_path.clone()),
                },
            }],
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, BluetoothAdapterReadings>,
    ) -> Element<'node, AdapterPowerMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node BluetoothAdapterReadings,
            gestures: &NodeGestures<'node, AdapterPowerMessage>,
        ) -> Element<'node, AdapterPowerMessage> {
            readings
                .freshness
                .value(&readings.adapter)
                .view(config, |adapter| {
                    row![
                        panel_text(&config.theme.font, power_description(&adapter.power)),
                        gestures.power_glyph().view(config),
                    ]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into()
                })
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &BluetoothAdapterReadings,
        ) -> Element<'node, AdapterPowerMessage> {
            status_glyph(
                Phosphor::Power(Weight::Regular).into(),
                power_status_look(&readings.adapter.power),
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
        message: AdapterPowerMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<AdapterPowerMessage> {
        match message {
            AdapterPowerMessage::Toggle(adapter) => logged_failure_task(
                "toggle Bluetooth adapter".to_owned(),
                toggle_adapter_power(adapter),
            )
            .into(),
            AdapterPowerMessage::State(message) => self.state.update(message),
        }
    }
}

impl HoverCarded for AdapterPowerControl {
    type CardInput<'input> = PlacedReading<'input, BluetoothAdapterReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(BLUETOOTH_POWER_NAME)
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
                "Status",
                dictionary_table([
                    LabeledValue::new("Adapter", readings.adapter.controller_name.as_str()),
                    LabeledValue::new("Power", power_description(&readings.adapter.power)),
                ]),
            )]
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
