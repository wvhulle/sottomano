use sottomano_panel_nodes::group_indicators::{
    group_notices::ShellNotice,
    node_tree::{MenuGroup, settle_discovered_groups},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, menu_handles::menu_group_keys::NetworkGroupKey,
    notification_toasts::membership_changes::MemberBaseline,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::bluez_bluetooth::{Bluetooth, BluetoothSource},
};
use sottomano_toml_config::Config;

pub use self::bluetooth_adapter::{BluetoothAdapterGroup, BluetoothAdapterMessage};
use self::{
    adapter_radio::adapter_naming,
    peripheral_notices::{connected_peripherals, peripheral_notices},
};
use super::NetworkMenu;

mod adapter_power;
mod adapter_radio;
pub mod bluetooth_adapter;
mod connected_device;
mod peripheral_connection;
mod peripheral_labels;
mod peripheral_notices;
pub mod reconnect_churn_counting;

impl NetworkMenu {
    pub(super) fn receive_bluetooth(
        &mut self,
        delivery: Result<Bluetooth, <BluetoothSource as Source>::SourceError>,
        config: &Config,
        clock: Clock,
    ) -> Vec<ShellNotice> {
        let baseline = match self.readings.bluetooth.get() {
            Some(bluetooth) => MemberBaseline::Delivered(connected_peripherals(bluetooth)),
            None => MemberBaseline::Awaiting,
        };
        self.readings.bluetooth.receive(delivery, clock);
        let Some(bluetooth) = self.readings.bluetooth.get() else {
            return Vec::new();
        };
        self.readings.reconnects.observe(bluetooth, clock.utc());
        peripheral_notices(
            &baseline,
            &connected_peripherals(bluetooth),
            &config.panel_menus.network.bluetooth.sounds,
        )
    }

    pub(super) fn reconcile_bluetooth_adapters(&mut self) -> Vec<NetworkGroupKey> {
        let system_bus = &self.system_bus;
        let discovered = self
            .readings
            .bluetooth
            .get()
            .into_iter()
            .flat_map(|bluetooth| {
                bluetooth.adapters.iter().map(move |adapter| {
                    (
                        NetworkGroupKey::BluetoothAdapter(adapter.controller_name.clone()),
                        move || -> Box<dyn MenuGroup<NetworkMenu>> {
                            Box::new(BluetoothAdapterGroup::new(
                                adapter.clone(),
                                adapter_naming(bluetooth, adapter),
                                system_bus,
                            ))
                        },
                    )
                })
            });
        settle_discovered_groups(
            &mut self.groups,
            |key| matches!(key, NetworkGroupKey::BluetoothAdapter(_)),
            discovered,
        )
    }
}
