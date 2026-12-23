use futures::{Stream, StreamExt, TryStreamExt, stream, try_join};
use uom::si::f64::InformationRate;
use zbus::Connection;

use crate::{
    ReadCadence, Source,
    backing_service_availability::Availability,
    network_connectivity::{
        interface_bus_attachment::{AdapterIdentity, InterfaceAttachment},
        network_manager_proxies, nm_samples,
        sysfs_interface_faults::InterfaceFaultCounters,
    },
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SystemBus, name_owned},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionProfile {
    Named(String),
    Unassigned,
}

#[derive(Debug, Clone)]
pub struct Link {
    pub connection: ConnectionProfile,
    pub mac: String,
    pub ipv4: network_manager_proxies::AddressAssignment,
    pub ipv6: network_manager_proxies::AddressAssignment,
    pub dns: Vec<String>,
    pub speed: InformationRate,
    pub mtu: u32,
    pub fault_counters: InterfaceFaultCounters,
}

#[derive(Debug, Clone)]
pub struct PortState {
    pub name: String,
    pub attachment: InterfaceAttachment,
    pub link_state: network_manager_proxies::LinkPhase,
}

#[derive(Debug, Clone)]
pub struct Ethernet {
    pub ports: Vec<PortState>,
}

impl Ethernet {
    #[must_use]
    pub fn connected_count(&self) -> usize {
        self.ports
            .iter()
            .filter(|port| port.link_state == network_manager_proxies::LinkPhase::Up)
            .count()
    }
}

#[derive(Debug, Clone)]
pub enum PortLink {
    Up(Box<Link>),
    Down,
}

#[derive(Debug, Clone)]
pub struct Port {
    pub name: String,
    pub adapter: AdapterIdentity,
    pub link: PortLink,
}

#[derive(Debug, Clone)]
pub struct EthernetDetails {
    pub ports: Vec<Port>,
}

async fn port(
    connection: &Connection,
    device: network_manager_proxies::DeviceInfo,
) -> zbus::Result<Port> {
    let adapter = AdapterIdentity::net_interface(&device.interface);
    let link = if device.link_state == network_manager_proxies::LinkPhase::Up {
        PortLink::Up(Box::new(link(connection, &device).await?))
    } else {
        PortLink::Down
    };
    Ok(Port {
        adapter,
        name: device.interface,
        link,
    })
}

async fn link(
    connection: &Connection,
    device: &network_manager_proxies::DeviceInfo,
) -> zbus::Result<Link> {
    let (ip, active_connection, mac, speed, mtu) = try_join!(
        network_manager_proxies::ip(connection, device),
        network_manager_proxies::active_connection(device),
        network_manager_proxies::hw_address(device),
        network_manager_proxies::wired_speed(connection, device),
        network_manager_proxies::mtu(device)
    )?;
    let profile = match network_manager_proxies::assigned_object_path(active_connection) {
        Some(active_connection) => ConnectionProfile::Named(
            network_manager_proxies::connection_id(connection, active_connection).await?,
        ),
        None => ConnectionProfile::Unassigned,
    };
    Ok(Link {
        connection: profile,
        mac,
        ipv4: ip.v4,
        ipv6: ip.v6,
        dns: ip.dns,
        speed,
        mtu,
        fault_counters: InterfaceFaultCounters::from(device.interface.as_str()),
    })
}

async fn ethernet_devices(
    connection: &Connection,
) -> Result<Vec<network_manager_proxies::DeviceInfo>, BusReadError> {
    network_manager_proxies::devices_of_kind(
        connection,
        network_manager_proxies::DeviceKind::Ethernet,
    )
    .await
}

async fn read(connection: Connection) -> Result<Ethernet, BusReadError> {
    Ok(Ethernet {
        ports: ethernet_devices(&connection)
            .await?
            .into_iter()
            .map(|device| PortState {
                attachment: InterfaceAttachment::from(device.interface.as_str()),
                link_state: device.link_state,
                name: device.interface,
            })
            .collect(),
    })
}

async fn read_details(connection: Connection) -> Result<EthernetDetails, BusReadError> {
    let devices = ethernet_devices(&connection).await?;
    let ports = stream::iter(devices)
        .map(|device| port(&connection, device))
        .buffered(network_manager_proxies::BUS_OBJECT_READS_IN_FLIGHT)
        .try_collect::<Vec<_>>()
        .await?;
    Ok(EthernetDetails { ports })
}

#[derive(Debug, Clone, Hash)]
pub struct EthernetSource {
    pub system_bus: SystemBus,
}

impl Source for EthernetSource {
    type Value = Ethernet;
    type SourceError = BusReadError;

    const NAME: &'static str = "Ethernet";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus = self.system_bus.clone();
        let system = system_bus.connection;
        name_owned(system.clone(), network_manager_proxies::SERVICE).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => Err(BusReadError::Absent),
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Ethernet, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        let system = system_bus.connection;
        nm_samples(
            system.clone(),
            network_manager_proxies::UPLINK_PROPERTIES,
            read,
        )
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

#[derive(Debug, Clone, Hash)]
pub struct EthernetDetailsSource {
    pub system_bus: SystemBus,
}

impl Source for EthernetDetailsSource {
    type Value = EthernetDetails;
    type SourceError = BusReadError;

    const NAME: &'static str = "Ethernet details";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus = self.system_bus.clone();
        let system = system_bus.connection;
        name_owned(system.clone(), network_manager_proxies::SERVICE).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => Err(BusReadError::Absent),
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<EthernetDetails, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        let system = system_bus.connection;
        nm_samples(
            system.clone(),
            &[
                network_manager_proxies::MANAGER_PROPERTIES,
                network_manager_proxies::DEVICE_PROPERTIES,
                network_manager_proxies::WIRED_PROPERTIES,
                network_manager_proxies::IP4_CONFIG_PROPERTIES,
                network_manager_proxies::IP6_CONFIG_PROPERTIES,
            ],
            read_details,
        )
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
