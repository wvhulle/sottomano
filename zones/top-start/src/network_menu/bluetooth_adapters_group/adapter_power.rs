use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures,
        PowerGlyph, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_commands::network_connectivity::bluez_bluetooth_commands::toggle_adapter_power;
use sottomano_system_readings::network_connectivity::bluez_bluetooth::AdapterPower;
use sottomano_toml_config::Config;

use super::{
    adapter_radio::power_description,
    bluetooth_adapter::{BluetoothAdapterGroup, BluetoothAdapterInput, BluetoothIndicatorMessage},
};
use crate::network_menu::discovery_freshness::DiscoveryFreshness;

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
    pub state: ChildState,
    pub sections: BTreeMap<AdapterPowerControlSection, SectionNode<AdapterPowerControl>>,
    pub press_states: PressStates<AdapterPowerControl, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdapterPowerControlSection {
    Status,
}

impl Default for AdapterPowerControl {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                AdapterPowerControlSection::Status,
                SectionNode::<AdapterPowerControl>::listed(
                    "Status",
                    |_node, input, _config, _clock| {
                        input.discovery.section(|_| {
                            SectionBody::from(dictionary_table([
                                LabeledValue::new(
                                    "Adapter",
                                    input.adapter.controller_name.as_str(),
                                ),
                                LabeledValue::new("Power", power_description(&input.adapter.power)),
                            ]))
                        })
                    },
                ),
            )]),
            press_states: PressStates::<AdapterPowerControl, SwitchPosition>::switched(
                |_node, input| PressOffer::Offered(SwitchPosition::from(&input.adapter.power)),
                SwitchPressTexts {
                    turns_on: "turn this Bluetooth adapter on",
                    turns_off: "turn this Bluetooth adapter off",
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: BluetoothIndicatorMessage::PowerToggled,
                },
            ),
        }
    }
}

impl Display for AdapterPowerControl {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Bluetooth power")
    }
}

impl Index<AdapterPowerControlSection> for AdapterPowerControl {
    type Output = SectionNode<AdapterPowerControl>;

    fn index(&self, section: AdapterPowerControlSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AdapterPowerControl {
    type ChildKey = AdapterPowerControlSection;
    type Child = SectionNode<AdapterPowerControl>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = BluetoothAdapterInput<'parent>;
    type Message = BluetoothIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AdapterPowerControlSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<BluetoothAdapterGroup> for AdapterPowerControl {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Power(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: BluetoothAdapterInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, BluetoothIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            power_status_look(&input.adapter.power),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: BluetoothAdapterInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, BluetoothIndicatorMessage> {
        DiscoveryFreshness::from(input.discovery)
            .value(input.adapter)
            .controlled_view(config, |adapter| ControlledValue::Controlled {
                reading: panel_text(&config.theme.font, power_description(&adapter.power)).into(),
                control: PowerGlyph::Switch(SwitchPosition::from(&adapter.power)).view(config),
            })
    }

    fn update(
        &mut self,
        message: BluetoothIndicatorMessage,
        input: BluetoothAdapterInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<BluetoothIndicatorMessage>> {
        let BusLink::Connected(system_bus) = input.system_bus else {
            return NodeAction::None;
        };
        match message {
            BluetoothIndicatorMessage::PowerToggled => logged_failure_task(
                "toggle Bluetooth adapter".to_owned(),
                toggle_adapter_power(system_bus.clone(), input.adapter.object_path.clone()),
            )
            .into(),
            BluetoothIndicatorMessage::DisconnectPressed => NodeAction::None,
        }
    }

    fn gestures<'node>(
        &'node self,
        input: BluetoothAdapterInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, BluetoothIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
