use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{ChildState, IndicatorNode, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        input_report_sections::{KernelErrorListing, KernelErrorSpan, ListedKernelError},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    network_connectivity::bluez_bluetooth::{AdapterPower, Bluetooth, BluetoothAdapter},
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::bluetooth_adapter::{
    BluetoothAdapterGroup, BluetoothAdapterInput, BluetoothIndicatorMessage,
};
use crate::network_menu::discovery_freshness::DiscoveryFreshness;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterNaming {
    SoleAdapter,
    OneOfSeveral { label: String },
}

pub(super) fn adapter_naming(bluetooth: &Bluetooth, adapter: &BluetoothAdapter) -> AdapterNaming {
    if bluetooth.adapters.len() < 2 {
        return AdapterNaming::SoleAdapter;
    }
    let placement_label = adapter.placement.label().filter(|label| {
        bluetooth
            .adapters
            .iter()
            .filter(|sibling| sibling.placement.label() == Some(*label))
            .count()
            == 1
    });
    AdapterNaming::OneOfSeveral {
        label: placement_label.map_or_else(|| adapter.controller_name.clone(), str::to_owned),
    }
}

pub(super) fn power_description(power: &AdapterPower) -> &'static str {
    match power {
        AdapterPower::Off => "off",
        AdapterPower::SwitchingOn => "turning on",
        AdapterPower::SwitchingOff => "turning off",
        AdapterPower::On(_) => "on",
    }
}

fn adapter_kernel_errors(
    row_input: BluetoothAdapterInput<'_>,
    clock: Clock,
) -> Vec<&DeviceKernelError> {
    let kernel_device = format!("+bluetooth:{}", row_input.adapter.controller_name);
    unexpired_events(
        row_input
            .kernel_errors
            .get()
            .map_or(&[][..], |kernel_errors| kernel_errors.errors.as_slice()),
        clock.wall,
    )
    .filter(|error| error.kernel_device == kernel_device)
    .collect()
}

fn radio_status_look(row_input: BluetoothAdapterInput<'_>, clock: Clock) -> StatusLook {
    match row_input.adapter.power {
        AdapterPower::SwitchingOn | AdapterPower::SwitchingOff => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
        AdapterPower::Off => StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        },
        AdapterPower::On(_) if !adapter_kernel_errors(row_input, clock).is_empty() => StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        },
        AdapterPower::On(_) => StatusLook::default(),
    }
}

pub(super) fn kernel_message_section(kernel_errors: &[&DeviceKernelError]) -> SectionBody {
    KernelErrorListing {
        span: KernelErrorSpan::LastTenMinutes,
        kernel_errors: kernel_errors
            .iter()
            .copied()
            .map(ListedKernelError::from)
            .collect(),
    }
    .body()
}

fn adapter_overview_section(adapter: &BluetoothAdapter) -> SectionBody {
    let connected_count = match &adapter.power {
        AdapterPower::On(powered) => vec![LabeledValue::new(
            "Connected",
            Quantity::count(powered.connected.len()),
        )],
        AdapterPower::Off | AdapterPower::SwitchingOn | AdapterPower::SwitchingOff => Vec::new(),
    };
    SectionBody::from(dictionary_table(
        [
            LabeledValue::new("Controller", adapter.controller_name.as_str()),
            LabeledValue::new("Power", power_description(&adapter.power)),
        ]
        .into_iter()
        .chain(connected_count),
    ))
}

pub struct AdapterRadio {
    pub state: ChildState,
    pub sections: BTreeMap<AdapterRadioSection, SectionNode<AdapterRadio>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdapterRadioSection {
    Adapter,
    KernelMessages,
}

impl Default for AdapterRadio {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    AdapterRadioSection::Adapter,
                    SectionNode::<AdapterRadio>::listed(
                        "Adapter",
                        |_node, input, _config, _clock| {
                            input
                                .discovery
                                .section(|_| adapter_overview_section(input.adapter))
                        },
                    ),
                ),
                (
                    AdapterRadioSection::KernelMessages,
                    SectionNode::<AdapterRadio>::listed(
                        "Kernel messages",
                        |_node, input, _config, clock| {
                            input.kernel_errors.section(|_| {
                                kernel_message_section(&adapter_kernel_errors(input, clock))
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for AdapterRadio {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Bluetooth adapter")
    }
}

impl Index<AdapterRadioSection> for AdapterRadio {
    type Output = SectionNode<AdapterRadio>;

    fn index(&self, section: AdapterRadioSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AdapterRadio {
    type ChildKey = AdapterRadioSection;
    type Child = SectionNode<AdapterRadio>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = BluetoothAdapterInput<'parent>;
    type Message = BluetoothIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AdapterRadioSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<BluetoothAdapterGroup> for AdapterRadio {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Bluetooth(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: BluetoothAdapterInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, BluetoothIndicatorMessage> {
        let glyph = match input.adapter.power {
            AdapterPower::On(_) | AdapterPower::SwitchingOn => self.node_glyph(),
            AdapterPower::Off | AdapterPower::SwitchingOff => {
                Phosphor::BluetoothSlash(Weight::Regular).into()
            }
        };
        status_glyph(
            glyph,
            radio_status_look(input, clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: BluetoothAdapterInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, BluetoothIndicatorMessage> {
        ControlledValue::Uncontrolled(
            DiscoveryFreshness::from(input.discovery)
                .value(input.adapter)
                .view(config, |adapter| {
                    let label = match input.naming {
                        AdapterNaming::OneOfSeveral { label } if !label.is_empty() => {
                            panel_text(&config.theme.font, label.clone()).into()
                        }
                        AdapterNaming::SoleAdapter | AdapterNaming::OneOfSeveral { .. } => {
                            Space::new().into()
                        }
                    };
                    let badge = match adapter.power.connected_devices().len() {
                        0 => ReadoutBadge::Unbadged,
                        connected_count => ReadoutBadge::Counted(connected_count),
                    };
                    badged(config, label, badge, radio_status_look(input, clock))
                }),
        )
    }
}
