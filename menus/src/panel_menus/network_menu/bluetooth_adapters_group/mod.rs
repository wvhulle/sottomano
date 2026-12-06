use iced::Element;
use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;
use sottomano_toml_config::Config;

use self::{
    adapter_power_row::AdapterPowerRow, adapter_radio_row::AdapterRadioRow,
    connected_device_row::ConnectedDeviceRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::gaming_menu::gamepad_group::GamepadGroup,
};

mod adapter_power_row;
mod adapter_radio_row;
mod connected_device_row;
mod peripheral_notices;
mod reconnect_churn_counting;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
    notification_toasts::membership_changes::MemberBaseline,
};
use sottomano_system_commands::network_connectivity::bluez_bluetooth_commands::{
    disconnect_bluetooth_device, toggle_adapter_power,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::bluez_bluetooth::{Bluetooth, BluetoothAdapter},
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
    systemd_units_journal::journal_device_kernel_errors::{
        DeviceKernelError, device_kernel_error_windows,
    },
};
use sottomano_toml_config::event_sounds::PresenceSounds;
use zbus::zvariant::OwnedObjectPath;

use self::{
    adapter_radio_row::AdapterNaming,
    peripheral_notices::{connected_peripherals, peripheral_notices},
    reconnect_churn_counting::ReconnectHistory,
};
use crate::group_indicators::{
    group_notices::GroupUpdate, subscribed_snapshot::SubscribedSnapshot,
};

#[derive(Debug)]
pub enum BluetoothMessage {
    Snapshot(Box<SnapshotDelivery<Bluetooth>>),
    KernelErrors(Vec<DeviceKernelError>),
}

#[derive(Debug, Clone)]
pub enum BluetoothInteraction {
    ToggleAdapterPower(OwnedObjectPath),
    Disconnect(OwnedObjectPath),
}

fn adapter_group_title(naming: AdapterNaming) -> IndicatorGroupTitle {
    match naming {
        AdapterNaming::SoleAdapter => {
            IndicatorGroupTitle::fixed(IndicatorGroupFamily::BluetoothAdapters.title())
        }
        AdapterNaming::OneOfSeveral { label } => IndicatorGroupTitle::Named(
            format!(
                "{} {label}",
                IndicatorGroupFamily::BluetoothAdapters.title()
            )
            .into(),
        ),
    }
}

#[derive(Default)]
pub struct BluetoothAdaptersGroup {
    bluetooth: SubscribedSnapshot<Bluetooth>,
    reconnects: ReconnectHistory,
    kernel_errors: Vec<DeviceKernelError>,
}

impl BluetoothAdaptersGroup {
    pub fn subscription(buses: &DesktopBuses) -> Subscription<BluetoothMessage> {
        Subscription::batch([
            snapshot_subscription::<Bluetooth>(buses.clone())
                .map(|delivery| BluetoothMessage::Snapshot(Box::new(delivery))),
            Subscription::run(device_kernel_error_windows).map(BluetoothMessage::KernelErrors),
        ])
    }

    pub fn update(
        &mut self,
        message: BluetoothMessage,
        clock: Clock,
        sounds: &PresenceSounds,
    ) -> GroupUpdate<BluetoothMessage> {
        match message {
            BluetoothMessage::Snapshot(delivery) => {
                let baseline = match self.bluetooth.get() {
                    Some(bluetooth) => MemberBaseline::Delivered(connected_peripherals(bluetooth)),
                    None => MemberBaseline::Awaiting,
                };
                self.bluetooth.receive(*delivery, clock);
                self.observe_latest_snapshot(clock);
                let notices = match self.bluetooth.get() {
                    Some(bluetooth) => {
                        peripheral_notices(&baseline, &connected_peripherals(bluetooth), sounds)
                    }
                    None => Vec::new(),
                };
                GroupUpdate::from(Task::none()).with_notices(notices)
            }
            BluetoothMessage::KernelErrors(kernel_errors) => {
                self.kernel_errors = kernel_errors;
                GroupUpdate::from(Task::none())
            }
        }
    }

    pub fn interact(&mut self, interaction: BluetoothInteraction) -> Task<BluetoothMessage> {
        match interaction {
            BluetoothInteraction::ToggleAdapterPower(adapter) => logged_failure_task(
                "toggle Bluetooth adapter".to_owned(),
                toggle_adapter_power(adapter),
            ),
            BluetoothInteraction::Disconnect(device) => logged_failure_task(
                "disconnect Bluetooth device".to_owned(),
                disconnect_bluetooth_device(device),
            ),
        }
    }

    fn observe_latest_snapshot(&mut self, clock: Clock) {
        let Some(bluetooth) = self.bluetooth.get() else {
            return;
        };
        self.reconnects.observe(bluetooth, clock.utc());
    }

    fn adapter_naming(&self, adapter: &BluetoothAdapter) -> AdapterNaming {
        let Some(bluetooth) = self.bluetooth.get() else {
            return AdapterNaming::SoleAdapter;
        };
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
}

#[derive(Clone, Copy)]
pub struct BluetoothAdapterNode<'model> {
    pub bluetooth_adapters: &'model BluetoothAdaptersGroup,
    pub adapter: &'model BluetoothAdapter,
    pub gamepad: &'model GamepadGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> BluetoothAdapterNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::BluetoothAdapters,
            self.adapter.controller_name.clone(),
        )
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        adapter_group_title(self.bluetooth_adapters.adapter_naming(self.adapter))
    }

    fn header(&self, clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            self.bluetooth_adapters
                .adapter_radio_row(self.adapter, clock)
                .with_headline_glyph(Phosphor::BluetoothConnected(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for BluetoothAdapterNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let bluetooth_adapters = self.bluetooth_adapters;
        let adapter = self.adapter;
        let gamepad = self.gamepad;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        [bluetooth_adapters.adapter_radio_row(adapter, clock)]
            .into_iter()
            .map(|indicator| Box::new(AdapterRadioRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                [bluetooth_adapters.adapter_power_row(adapter)]
                    .into_iter()
                    .map(|indicator| {
                        Box::new(AdapterPowerRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                bluetooth_adapters
                    .connected_device_rows(
                        adapter,
                        &|hardware_address: &str| {
                            gamepad.report_timing_for_address(hardware_address)
                        },
                        clock,
                    )
                    .into_iter()
                    .map(|indicator| {
                        Box::new(ConnectedDeviceRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

impl BluetoothAdaptersGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
        gamepad: &'model GamepadGroup,
    ) -> Vec<BoxedNode<'model>> {
        self.bluetooth
            .get()
            .map(|bluetooth| bluetooth.adapters.as_slice())
            .unwrap_or_default()
            .iter()
            .map(|adapter| {
                Box::new(BluetoothAdapterNode {
                    bluetooth_adapters: self,
                    adapter,
                    gamepad,
                    config,
                    node_states,
                }) as BoxedNode<'model>
            })
            .collect()
    }
}
