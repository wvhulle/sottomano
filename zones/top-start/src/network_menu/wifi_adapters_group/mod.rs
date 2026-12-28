use sottomano_panel_nodes::group_indicators::node_tree::{MenuGroup, settle_discovered_groups};
use sottomano_surfaces::menu_handles::menu_group_keys::NetworkGroupKey;

pub use self::wifi_adapter::{WifiAdapterGroup, WifiAdapterMessage};
use super::{NetworkMenu, interface_group_titles::AttachmentTitles};

mod adapter_address;
mod adapter_connection;
mod adapter_dns;
mod adapter_signal;
mod all_radios;
pub mod wifi_adapter;

pub const ADAPTER_TITLES: AttachmentTitles = AttachmentTitles {
    built_in: "Wi-Fi",
    usb: "USB Wi-Fi",
};

impl NetworkMenu {
    pub(super) fn reconcile_wifi_adapters(&mut self) -> Vec<NetworkGroupKey> {
        let system_bus = &self.system_bus;
        let discovered = self.readings.wifi.get().into_iter().flat_map(|wifi| {
            let names =
                ADAPTER_TITLES.group_titles(wifi.adapters.iter().map(|adapter| adapter.attachment));
            wifi.adapters.iter().zip(names).map(move |(adapter, name)| {
                (
                    NetworkGroupKey::WifiAdapter(adapter.device.clone()),
                    move || -> Box<dyn MenuGroup<NetworkMenu>> {
                        Box::new(WifiAdapterGroup::new(
                            name,
                            adapter.clone(),
                            wifi.radio_power,
                            system_bus,
                        ))
                    },
                )
            })
        });
        settle_discovered_groups(
            &mut self.groups,
            |key| matches!(key, NetworkGroupKey::WifiAdapter(_)),
            discovered,
        )
    }
}
