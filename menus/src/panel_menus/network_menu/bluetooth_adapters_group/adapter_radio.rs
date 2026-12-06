use std::{iter::once, time::SystemTime};

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        input_report_sections::KernelErrorListing,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    network_connectivity::bluez_bluetooth::{AdapterPower, BluetoothAdapter},
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{BluetoothAdaptersGroup, BluetoothInteraction, BluetoothMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::network_menu::bluetooth_adapters_group::Bluetooth,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterNaming {
    SoleAdapter,
    OneOfSeveral { label: String },
}

pub struct AdapterRadioIndicator<'view> {
    pub adapter: &'view BluetoothAdapter,
    pub kernel_errors: Vec<&'view DeviceKernelError>,
}

pub(super) fn power_description(power: &AdapterPower) -> &'static str {
    match power {
        AdapterPower::Off => "off",
        AdapterPower::SwitchingOn => "turning on",
        AdapterPower::SwitchingOff => "turning off",
        AdapterPower::On(_) => "on",
    }
}

impl AdapterRadioIndicator<'_> {
    #[must_use]
    pub fn controller_kernel_device(controller_name: &str) -> String {
        format!("+bluetooth:{controller_name}")
    }

    fn overview_section(&self) -> Section {
        let connected_count = match &self.adapter.power {
            AdapterPower::On(powered) => Some(LabeledValue::new(
                "Connected",
                Quantity::count(powered.connected.len()),
            )),
            AdapterPower::Off | AdapterPower::SwitchingOn | AdapterPower::SwitchingOff => None,
        };
        Section::new(
            format!("Bluetooth {}", self.adapter.controller_name),
            dictionary_table(
                once(LabeledValue::new(
                    "Power",
                    power_description(&self.adapter.power),
                ))
                .chain(connected_count),
            ),
        )
    }
}

impl AdapterRadioIndicator<'_> {
    #[must_use]
    pub fn hover_card(&self) -> Vec<Section> {
        [
            Some(self.overview_section()),
            KernelErrorListing {
                kernel_errors: &self.kernel_errors,
            }
            .section(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl BluetoothAdaptersGroup {
    pub(super) fn adapter_indicator<'view>(
        &'view self,
        adapter: &'view BluetoothAdapter,
        now: SystemTime,
    ) -> AdapterRadioIndicator<'view> {
        let kernel_device =
            AdapterRadioIndicator::controller_kernel_device(&adapter.controller_name);
        AdapterRadioIndicator {
            adapter,
            kernel_errors: unexpired_events(&self.kernel_errors, now)
                .filter(|error| error.kernel_device == kernel_device)
                .collect(),
        }
    }
}

pub struct AdapterRadio<'model> {
    pub bluetooth_adapters: &'model BluetoothAdaptersGroup,
    pub adapter: &'model BluetoothAdapter,
}

impl<'model> PanelNode<'model> for AdapterRadio<'model> {
    type Message = BluetoothMessage;
    type Interaction = BluetoothInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Bluetooth adapter")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.adapter.power {
            AdapterPower::On(_) | AdapterPower::SwitchingOn => {
                Phosphor::Bluetooth(Weight::Regular).into()
            }
            AdapterPower::Off | AdapterPower::SwitchingOff => {
                Phosphor::BluetoothSlash(Weight::Regular).into()
            }
        })
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.bluetooth_adapters.bluetooth.hover_card_with(
            self.bluetooth_adapters
                .adapter_indicator(self.adapter, clock.wall)
                .hover_card(),
        )
    }
}

impl<'model> Indicator<'model> for AdapterRadio<'model> {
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
            label: match self.bluetooth_adapters.adapter_naming(self.adapter) {
                AdapterNaming::OneOfSeveral { label } if !label.is_empty() => {
                    ReadoutLabel::Labeled(label)
                }
                AdapterNaming::SoleAdapter | AdapterNaming::OneOfSeveral { .. } => {
                    ReadoutLabel::Unlabeled
                }
            },
            gauge: ReadoutGauge::Ungauged,
            badge: match self.adapter.power.connected_devices().len() {
                0 => ReadoutBadge::Unbadged,
                connected_count => ReadoutBadge::Counted(connected_count),
            },
        }
    }

    fn alert(
        &self,
        _bluetooth: &'model Bluetooth,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        let kernel_errors = self
            .bluetooth_adapters
            .adapter_indicator(self.adapter, clock.wall)
            .kernel_errors;
        IndicatorAlert::new(
            "Bluetooth adapter",
            match self.adapter.power {
                AdapterPower::SwitchingOn | AdapterPower::SwitchingOff => StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
                AdapterPower::Off => StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
                AdapterPower::On(_) if !kernel_errors.is_empty() => StatusLook {
                    severity: Severity::Warning,
                    ..StatusLook::default()
                },
                AdapterPower::On(_) => StatusLook::default(),
            },
        )
    }
}
