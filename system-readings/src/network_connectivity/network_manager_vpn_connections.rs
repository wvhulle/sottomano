use futures::{Stream, StreamExt, try_join};
use zbus::{Connection, OwnedObjectPath};

use crate::{
    ReadCadence, Source,
    backing_service_availability::Availability,
    network_connectivity::{
        network_manager_proxies::{
            self, ActiveVpn, AddressAssignment, LinkPhase, NmConnectionSwitch, VpnProfile,
        },
        nm_samples,
    },
    non_empty_text::non_empty,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SystemBus, name_owned},
};

const PLUGIN_SERVICE_PREFIX: &str = "org.freedesktop.NetworkManager.";

const WATCHED_VPN_PROPERTIES: &[&str] = &[
    network_manager_proxies::MANAGER_PROPERTIES,
    network_manager_proxies::SETTINGS_PROPERTIES,
    network_manager_proxies::ACTIVE_CONNECTION_PROPERTIES,
    network_manager_proxies::VPN_CONNECTION_PROPERTIES,
    network_manager_proxies::IP4_CONFIG_PROPERTIES,
    network_manager_proxies::IP6_CONFIG_PROPERTIES,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VpnState {
    Preparing,
    NeedsAuthentication,
    Connecting,
    AwaitingAddress,
    Activated,
    Failed,
    Disconnected,
}

impl From<u32> for VpnState {
    fn from(state_code: u32) -> Self {
        match state_code {
            1 => Self::Preparing,
            2 => Self::NeedsAuthentication,
            3 => Self::Connecting,
            4 => Self::AwaitingAddress,
            5 => Self::Activated,
            6 => Self::Failed,
            _ => Self::Disconnected,
        }
    }
}

impl VpnState {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Preparing => "preparing",
            Self::NeedsAuthentication => "needs authentication",
            Self::Connecting => "connecting",
            Self::AwaitingAddress => "getting an address",
            Self::Activated => "connected",
            Self::Failed => "failed",
            Self::Disconnected => "disconnected",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerBanner {
    Message(String),
    Silent,
}

impl From<&str> for ServerBanner {
    fn from(raw_banner: &str) -> Self {
        match raw_banner.trim() {
            "" => Self::Silent,
            message => Self::Message(message.to_owned()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveTunnel {
    pub vpn_state: VpnState,
    pub ipv4: AddressAssignment,
    pub ipv6: AddressAssignment,
    pub dns: Vec<String>,
    pub banner: ServerBanner,
    pub active_connection: OwnedObjectPath,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VpnProtocol {
    Named(String),
    PluginDefault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VpnRemoteGateway {
    Configured(String),
    Unconfigured,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VpnActivity {
    Inactive,
    Active(Box<ActiveTunnel>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpnConnection {
    pub name: String,
    pub plugin: String,
    pub protocol: VpnProtocol,
    pub remote_gateway: VpnRemoteGateway,
    pub settings_connection: OwnedObjectPath,
    pub activity: VpnActivity,
}

impl VpnConnection {
    #[must_use]
    pub fn protocol_label(&self) -> String {
        let VpnProtocol::Named(protocol) = &self.protocol else {
            return self.plugin.clone();
        };
        match protocol.as_str() {
            "gp" => "GlobalProtect".to_owned(),
            "anyconnect" => "Cisco AnyConnect".to_owned(),
            "nc" => "Juniper Network Connect".to_owned(),
            "pulse" => "Pulse Secure".to_owned(),
            "f5" => "F5 BIG-IP".to_owned(),
            "fortinet" => "FortiGate".to_owned(),
            "array" => "Array Networks".to_owned(),
            other => other.to_owned(),
        }
    }

    #[must_use]
    pub fn switch(&self) -> NmConnectionSwitch {
        match &self.activity {
            VpnActivity::Inactive => NmConnectionSwitch::Connect(self.settings_connection.clone()),
            VpnActivity::Active(tunnel) => {
                NmConnectionSwitch::Disconnect(tunnel.active_connection.clone())
            }
        }
    }

    #[must_use]
    pub fn link_phase(&self) -> LinkPhase {
        match &self.activity {
            VpnActivity::Inactive => LinkPhase::Down,
            VpnActivity::Active(tunnel) => match tunnel.vpn_state {
                VpnState::Activated => LinkPhase::Up,
                VpnState::Preparing
                | VpnState::NeedsAuthentication
                | VpnState::Connecting
                | VpnState::AwaitingAddress => LinkPhase::Switching,
                VpnState::Failed | VpnState::Disconnected => LinkPhase::Down,
            },
        }
    }

    fn claiming_active_vpn(profile: VpnProfile, active_vpns: &mut Vec<ActiveVpn>) -> Self {
        let plugin = profile
            .service_type
            .strip_prefix(PLUGIN_SERVICE_PREFIX)
            .unwrap_or(&profile.service_type)
            .to_owned();
        let data_field = |key: &str| profile.vpn_data.get(key).cloned().and_then(non_empty);
        let activity = active_vpns
            .iter()
            .position(|active_vpn| active_vpn.settings_connection == profile.settings_connection)
            .map(|position| active_vpns.swap_remove(position))
            .map_or(VpnActivity::Inactive, |active_vpn| {
                VpnActivity::Active(Box::new(ActiveTunnel {
                    vpn_state: VpnState::from(active_vpn.vpn_state_code),
                    ipv4: active_vpn.ip.v4,
                    ipv6: active_vpn.ip.v6,
                    dns: active_vpn.ip.dns,
                    banner: ServerBanner::from(active_vpn.banner.as_str()),
                    active_connection: active_vpn.active_connection,
                }))
            });
        Self {
            protocol: data_field("protocol").map_or(VpnProtocol::PluginDefault, VpnProtocol::Named),
            remote_gateway: data_field("gateway")
                .or_else(|| data_field("remote"))
                .map_or(VpnRemoteGateway::Unconfigured, VpnRemoteGateway::Configured),
            name: profile.name,
            plugin,
            settings_connection: profile.settings_connection,
            activity,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkManagerVpns {
    pub connections: Vec<VpnConnection>,
}

async fn read(connection: Connection) -> Result<NetworkManagerVpns, BusReadError> {
    let (profiles, mut active_vpns) = try_join!(
        network_manager_proxies::vpn_profiles(&connection),
        network_manager_proxies::active_vpns(&connection)
    )?;
    if profiles.is_empty() {
        return Err(BusReadError::Absent);
    }
    Ok(NetworkManagerVpns {
        connections: profiles
            .into_iter()
            .map(|profile| VpnConnection::claiming_active_vpn(profile, &mut active_vpns))
            .collect(),
    })
}

#[derive(Debug, Clone, Hash)]
pub struct NetworkManagerVpnsSource {
    pub system_bus: SystemBus,
}

impl Source for NetworkManagerVpnsSource {
    type Value = NetworkManagerVpns;
    type SourceError = BusReadError;

    const NAME: &'static str = "NetworkManager VPNs";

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
    ) -> impl Stream<Item = Result<NetworkManagerVpns, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        let system = system_bus.connection;
        nm_samples(system.clone(), WATCHED_VPN_PROPERTIES, read).fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
