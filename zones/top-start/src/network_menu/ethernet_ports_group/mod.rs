use sottomano_panel_nodes::group_indicators::node_tree::{MenuGroup, settle_discovered_groups};
use sottomano_surfaces::menu_handles::menu_group_keys::NetworkGroupKey;

pub use self::ethernet_port::{EthernetPortGroup, EthernetPortMessage};
use self::port_link::port_marking;
use super::{NetworkMenu, interface_group_titles::AttachmentTitles};

pub mod ethernet_port;
mod port_address;
mod port_connection;
mod port_dns;
mod port_link;

pub const PORT_TITLES: AttachmentTitles = AttachmentTitles {
    built_in: "Ethernet",
    usb: "USB Ethernet",
};

impl NetworkMenu {
    pub(super) fn reconcile_ethernet_ports(&mut self) -> Vec<NetworkGroupKey> {
        let system_bus = &self.system_bus;
        let discovered = self
            .readings
            .ethernet
            .get()
            .into_iter()
            .flat_map(|ethernet| {
                let names =
                    PORT_TITLES.group_titles(ethernet.ports.iter().map(|port| port.attachment));
                ethernet.ports.iter().zip(names).map(move |(port, name)| {
                    (
                        NetworkGroupKey::EthernetPort(port.name.clone()),
                        move || -> Box<dyn MenuGroup<NetworkMenu>> {
                            Box::new(EthernetPortGroup::new(
                                name,
                                port.clone(),
                                port_marking(&ethernet.ports, port),
                                system_bus,
                            ))
                        },
                    )
                })
            });
        settle_discovered_groups(
            &mut self.groups,
            |key| matches!(key, NetworkGroupKey::EthernetPort(_)),
            discovered,
        )
    }
}
