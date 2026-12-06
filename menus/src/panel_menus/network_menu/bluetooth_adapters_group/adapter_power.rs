use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::network_connectivity::bluez_bluetooth::{
    AdapterPower, BluetoothAdapter,
};
use sottomano_toml_config::Config;

use super::{BluetoothAdaptersGroup, BluetoothInteraction, BluetoothMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Press},
        toggle_control::SwitchPosition,
    },
    panel_menus::network_menu::bluetooth_adapters_group::{
        Bluetooth, adapter_radio::power_description,
    },
};
pub struct AdapterPowerSwitch<'view> {
    pub adapter: &'view BluetoothAdapter,
}

impl AdapterPowerSwitch<'_> {
    #[must_use]
    pub fn press_does(&self) -> &'static str {
        match self.adapter.power {
            AdapterPower::On(_) | AdapterPower::SwitchingOn => "turn this Bluetooth adapter off",
            AdapterPower::Off | AdapterPower::SwitchingOff => "turn this Bluetooth adapter on",
        }
    }
}

impl From<&AdapterPower> for SwitchPosition {
    fn from(adapter_power: &AdapterPower) -> Self {
        match adapter_power {
            AdapterPower::On(_) | AdapterPower::SwitchingOn => SwitchPosition::On,
            AdapterPower::Off | AdapterPower::SwitchingOff => SwitchPosition::Off,
        }
    }
}

impl AdapterPowerSwitch<'_> {
    #[must_use]
    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([
                LabeledValue::new("Adapter", self.adapter.controller_name.as_str()),
                LabeledValue::new("Power", power_description(&self.adapter.power)),
            ]),
        )]
    }
}

pub struct AdapterPowerControl<'model> {
    pub bluetooth_adapters: &'model BluetoothAdaptersGroup,
    pub adapter: &'model BluetoothAdapter,
}

impl<'model> PanelNode<'model> for AdapterPowerControl<'model> {
    type Message = BluetoothMessage;
    type Interaction = BluetoothInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Bluetooth power")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Power(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.bluetooth_adapters.bluetooth.hover_card_with(
            AdapterPowerSwitch {
                adapter: self.adapter,
            }
            .hover_card(),
        )
    }
}

impl<'model> Indicator<'model> for AdapterPowerControl<'model> {
    type Reading = Bluetooth;

    fn reading(&self) -> Held<'model, Bluetooth> {
        Held::from(&self.bluetooth_adapters.bluetooth)
    }

    fn readout(
        &self,
        _bluetooth: &'model Bluetooth,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(power_description(&self.adapter.power).to_owned()),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        _bluetooth: &'model Bluetooth,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            "Bluetooth power",
            match self.adapter.power {
                AdapterPower::SwitchingOn | AdapterPower::SwitchingOff => StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
                AdapterPower::Off => StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
                AdapterPower::On(_) => StatusLook::default(),
            },
        )
    }

    fn pressed(
        &self,
        _bluetooth: &'model Bluetooth,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, Self::Interaction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: SwitchPosition::from(&self.adapter.power),
                does: AdapterPowerSwitch {
                    adapter: self.adapter,
                }
                .press_does(),
                interaction: BluetoothInteraction::ToggleAdapterPower(
                    self.adapter.object_path.clone(),
                ),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
