use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        input_report_sections::{KernelErrorListing, KernelErrorSpan, ListedKernelError},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    network_connectivity::bluez_bluetooth::AdapterPower,
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::bluetooth_adapter::BluetoothAdapterRowFromParent;
use crate::network_menu::discovery_freshness::DiscoveryFreshness;

pub(super) const BLUETOOTH_ADAPTER_NAME: &str = "Bluetooth adapter";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterNaming {
    SoleAdapter,
    OneOfSeveral { label: String },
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
    row_input: BluetoothAdapterRowFromParent<'_>,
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

fn radio_status_look(row_input: BluetoothAdapterRowFromParent<'_>, clock: Clock) -> StatusLook {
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

pub struct AdapterRadio {
    pub state: IndicatorState,
}

impl AdapterRadio {
    pub fn icon_view<'node>(
        config: &Config,
        row_input: BluetoothAdapterRowFromParent<'_>,
        clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        let glyph = match row_input.adapter.power {
            AdapterPower::On(_) | AdapterPower::SwitchingOn => Phosphor::Bluetooth(Weight::Regular),
            AdapterPower::Off | AdapterPower::SwitchingOff => {
                Phosphor::BluetoothSlash(Weight::Regular)
            }
        };
        status_glyph(
            glyph.into(),
            radio_status_look(row_input, clock),
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node>(
        config: &'node Config,
        row_input: BluetoothAdapterRowFromParent<'node>,
        clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        DiscoveryFreshness::from(row_input.discovery)
            .value(row_input.adapter)
            .view(config, |adapter| {
                let label: Element<'node, NodeStateMessage> = match &row_input.naming {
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
                badged(config, label, badge, radio_status_look(row_input, clock))
            })
    }
}

impl PanelNode for AdapterRadio {
    type Message = NodeStateMessage;
    type FromParent<'parent> = BluetoothAdapterRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| Self::icon_view(config, from_parent, clock))
                    .value(Self::value_view(config, from_parent, clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(Self::icon_view(config, from_parent, clock))
                .value(Self::value_view(config, from_parent, clock))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Self::value_view(config, from_parent, clock),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for AdapterRadio {
    fn name(&self) -> NodeName {
        NodeName::fixed(BLUETOOTH_ADAPTER_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let row_input = from_parent;
        let sections: Vec<Section> = {
            let adapter = &row_input.adapter;
            let connected_count = match &adapter.power {
                AdapterPower::On(powered) => vec![LabeledValue::new(
                    "Connected",
                    Quantity::count(powered.connected.len()),
                )],
                AdapterPower::Off | AdapterPower::SwitchingOn | AdapterPower::SwitchingOff => {
                    Vec::new()
                }
            };
            let overview = row_input.discovery.titled_section("Adapter", |_| {
                SectionBody::from(dictionary_table(
                    [
                        LabeledValue::new("Controller", adapter.controller_name.as_str()),
                        LabeledValue::new("Power", power_description(&adapter.power)),
                    ]
                    .into_iter()
                    .chain(connected_count),
                ))
            });
            let kernel_errors = adapter_kernel_errors(row_input, clock);
            vec![
                overview,
                row_input
                    .kernel_errors
                    .titled_section("Kernel messages", |_| {
                        KernelErrorListing {
                            span: KernelErrorSpan::LastTenMinutes,
                            kernel_errors: kernel_errors
                                .iter()
                                .copied()
                                .map(ListedKernelError::from)
                                .collect(),
                        }
                        .body()
                    }),
            ]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
