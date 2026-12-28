use sottomano_panel_nodes::group_indicators::node_tree::{MenuGroup, settle_discovered_groups};
use sottomano_surfaces::{
    indicator_group_key::{IndicatorGroupFamily, NodeName},
    menu_handles::menu_group_keys::NetworkGroupKey,
};
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::MobileModems, network_manager_proxies::RadioPower,
};

pub use self::mobile_modem::{MobileModemGroup, MobileModemMessage};
use super::NetworkMenu;

mod all_radios;
pub mod mobile_modem;
mod modem_address;
mod modem_connection;
mod modem_data;
mod modem_signal;

pub(super) fn any_radio_power(mobile_modems: &MobileModems) -> RadioPower {
    if mobile_modems
        .modems
        .iter()
        .any(|modem| modem.radio_power() == RadioPower::On)
    {
        RadioPower::On
    } else {
        RadioPower::Off
    }
}

impl NetworkMenu {
    pub(super) fn reconcile_mobile_modems(&mut self) -> Vec<NetworkGroupKey> {
        let system_bus = &self.system_bus;
        let discovered = self
            .readings
            .mobile_modems
            .get()
            .into_iter()
            .flat_map(|mobile_modems| {
                mobile_modems
                    .modems
                    .iter()
                    .enumerate()
                    .map(move |(preceding_modems, modem)| {
                        (
                            NetworkGroupKey::MobileModem(modem.modem_path.clone()),
                            move || -> Box<dyn MenuGroup<NetworkMenu>> {
                                Box::new(MobileModemGroup::new(
                                    NodeName::numbered_from_second(
                                        IndicatorGroupFamily::MobileModems.title(),
                                        preceding_modems,
                                    ),
                                    modem.clone(),
                                    any_radio_power(mobile_modems),
                                    system_bus,
                                ))
                            },
                        )
                    })
            });
        settle_discovered_groups(
            &mut self.groups,
            |key| matches!(key, NetworkGroupKey::MobileModem(_)),
            discovered,
        )
    }
}
