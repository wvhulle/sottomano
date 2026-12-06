use std::{iter::once, time::SystemTime};

use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        input_report_sections::KernelErrorListing,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    network_connectivity::bluez_bluetooth::{AdapterPower, BluetoothAdapter},
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::severity::Severity;

use super::{BluetoothAdapterNode, BluetoothAdaptersGroup};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterNaming {
    SoleAdapter,
    OneOfSeveral { label: String },
}

pub struct AdapterRadioIndicator<'view> {
    pub adapter: &'view BluetoothAdapter,
    pub naming: AdapterNaming,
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

impl<'view> AdapterRadioIndicator<'view> {
    #[must_use]
    pub fn indicator(self) -> GroupIndicator<'view> {
        let glyph = match self.adapter.power {
            AdapterPower::On(_) | AdapterPower::SwitchingOn => {
                Phosphor::Bluetooth(Weight::Regular).into()
            }
            AdapterPower::Off | AdapterPower::SwitchingOff => {
                Phosphor::BluetoothSlash(Weight::Regular).into()
            }
        };
        let state = match self.adapter.power {
            AdapterPower::SwitchingOn | AdapterPower::SwitchingOff => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            AdapterPower::Off => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            AdapterPower::On(_) if !self.kernel_errors.is_empty() => StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
            AdapterPower::On(_) => StatusLook::default(),
        };
        let label = match &self.naming {
            AdapterNaming::OneOfSeveral { label } if !label.is_empty() => {
                ReadoutLabel::Labeled(label.clone())
            }
            AdapterNaming::SoleAdapter | AdapterNaming::OneOfSeveral { .. } => {
                ReadoutLabel::Unlabeled
            }
        };
        let badge = match self.adapter.power.connected_devices().len() {
            0 => ReadoutBadge::Unbadged,
            connected_count => ReadoutBadge::Counted(connected_count),
        };
        GroupIndicator::glyph_only("Bluetooth adapter", glyph)
            .with_status_look(state)
            .with_readout(IndicatorReadout {
                label,
                gauge: ReadoutGauge::Ungauged,
                badge,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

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
    pub(super) fn adapter_radio_row<'view>(
        &'view self,
        adapter: &'view BluetoothAdapter,
        clock: Clock,
    ) -> GroupIndicator<'view> {
        self.adapter_indicator(adapter, clock.wall)
            .indicator()
            .with_hover_card(Box::new(move |card_clock| {
                self.bluetooth.hover_card_with(
                    self.adapter_indicator(adapter, card_clock.wall)
                        .hover_card(),
                )
            }))
    }

    fn adapter_indicator<'view>(
        &'view self,
        adapter: &'view BluetoothAdapter,
        now: SystemTime,
    ) -> AdapterRadioIndicator<'view> {
        let kernel_device =
            AdapterRadioIndicator::controller_kernel_device(&adapter.controller_name);
        AdapterRadioIndicator {
            adapter,
            naming: self.adapter_naming(adapter),
            kernel_errors: unexpired_events(&self.kernel_errors, now)
                .filter(|error| error.kernel_device == kernel_device)
                .collect(),
        }
    }
}

pub struct AdapterRadioRow<'model> {
    pub group: BluetoothAdapterNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for AdapterRadioRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
