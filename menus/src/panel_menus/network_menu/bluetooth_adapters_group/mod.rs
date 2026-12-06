use sottomano_toml_config::Config;

use self::{
    adapter_power::AdapterPowerControl, adapter_radio::AdapterRadio,
    connected_device::ConnectedPeripheral,
};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{ErasedGroup, ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
    },
    panel_menus::gaming_menu::gamepad_group::GamepadGroup,
};

mod adapter_power;
mod adapter_radio;
mod connected_device;
mod peripheral_notices;
mod reconnect_churn_counting;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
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
    adapter_radio::AdapterNaming,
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

fn adapter_group_title(naming: AdapterNaming) -> NodeName {
    match naming {
        AdapterNaming::SoleAdapter => {
            NodeName::fixed(IndicatorGroupFamily::BluetoothAdapters.title())
        }
        AdapterNaming::OneOfSeveral { label } => NodeName::Named(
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

    pub(super) fn adapter_naming(&self, adapter: &BluetoothAdapter) -> AdapterNaming {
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

pub struct BluetoothController<'model> {
    pub bluetooth_adapters: &'model BluetoothAdaptersGroup,
    pub adapter: &'model BluetoothAdapter,
    pub gamepad: &'model GamepadGroup,
}

impl<'model> PanelNode<'model> for BluetoothController<'model> {
    type Message = BluetoothMessage;
    type Interaction = BluetoothInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        adapter_group_title(self.bluetooth_adapters.adapter_naming(self.adapter))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::BluetoothConnected(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let bluetooth_adapters = self.bluetooth_adapters;
        let adapter = self.adapter;
        let gamepad = self.gamepad;
        [
            ErasedIndicator(AdapterRadio {
                bluetooth_adapters,
                adapter,
            })
            .into(),
            ErasedIndicator(AdapterPowerControl {
                bluetooth_adapters,
                adapter,
            })
            .into(),
        ]
        .into_iter()
        .chain(adapter.power.connected_devices().iter().map(|device| {
            ErasedIndicator(ConnectedPeripheral {
                bluetooth_adapters,
                adapter,
                device,
                gamepad,
            })
            .into()
        }))
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for BluetoothController<'model> {
    type Headline = ErasedIndicator<AdapterRadio<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::BluetoothAdapters,
            self.adapter.controller_name.clone(),
        )
    }

    fn headline(&self) -> ErasedIndicator<AdapterRadio<'model>> {
        ErasedIndicator(AdapterRadio {
            bluetooth_adapters: self.bluetooth_adapters,
            adapter: self.adapter,
        })
    }
}

impl BluetoothAdaptersGroup {
    #[must_use]
    pub fn group_nodes<'model>(
        &'model self,
        gamepad: &'model GamepadGroup,
    ) -> Vec<ErasedNode<'model>> {
        self.bluetooth
            .get()
            .map(|bluetooth| bluetooth.adapters.as_slice())
            .unwrap_or_default()
            .iter()
            .map(|adapter| {
                ErasedGroup(BluetoothController {
                    bluetooth_adapters: self,
                    adapter,
                    gamepad,
                })
                .into()
            })
            .collect()
    }
}
