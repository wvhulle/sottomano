use std::{
    collections::{BTreeSet, HashMap},
    fmt::{self, Display, Formatter},
    future::ready,
    net::IpAddr,
    str::FromStr,
    time::Duration,
};

use futures::{Stream, StreamExt, stream};
use ipnet::IpNet;
use serde::Deserialize;
use sottomano_app_integration::finished_commands::{self, successful_stdout};
use tokio::process::Command;

use crate::{
    PolledSource, ReadCadence, Source,
    backing_service_availability::Availability,
    network_connectivity::tailscale_status::{
        Error, TailscaleNodeJson, TailscaleStatusJson, null_as_empty,
    },
    source_loops::poll_loop,
    system_protocol_clients::command_availability::program_availability,
};

const TAILSCALE_INBOUND_ACCESS_POLLING: Duration = Duration::from_mins(1);

const ANY_ADDRESS: &str = "*";
const ANY_SOURCE_NAME: &str = "anyone";
const SERVICE_NAME_PREFIX: &str = "svc:";
const HIGHEST_PORT: u16 = 65535;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum InboundDestination {
    ThisMachine,
    HostedService { service_name: String },
    SubnetRoute { network: String },
    ExitNodeInternet,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum InboundPorts {
    All,
    Single(u16),
    Range { first: u16, last: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct InboundAccessRule {
    pub source_name: String,
    pub destination: InboundDestination,
    pub ports: InboundPorts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailscaleInboundAccess {
    pub rules: Vec<InboundAccessRule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
enum FilterAddress {
    Any,
    Network(IpNet),
    Range { first: IpAddr, last: IpAddr },
}

#[derive(Debug)]
struct UnreadableFilterAddress {
    text: String,
}

impl Display for UnreadableFilterAddress {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "unreadable packet filter address {}", self.text)
    }
}

impl FromStr for FilterAddress {
    type Err = UnreadableFilterAddress;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let unreadable = || UnreadableFilterAddress {
            text: text.to_owned(),
        };
        if text == ANY_ADDRESS {
            return Ok(FilterAddress::Any);
        }
        if text.contains('/') {
            return text
                .parse()
                .map(FilterAddress::Network)
                .map_err(|_| unreadable());
        }
        match text.split_once('-') {
            Some((first, last)) => Ok(FilterAddress::Range {
                first: first.parse().map_err(|_| unreadable())?,
                last: last.parse().map_err(|_| unreadable())?,
            }),
            None => text
                .parse::<IpAddr>()
                .map(|host_address| FilterAddress::Network(IpNet::from(host_address)))
                .map_err(|_| unreadable()),
        }
    }
}

impl TryFrom<String> for FilterAddress {
    type Error = UnreadableFilterAddress;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl Display for FilterAddress {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            FilterAddress::Any => formatter.write_str(ANY_SOURCE_NAME),
            FilterAddress::Network(network) => match self.host_address() {
                Some(host_address) => host_address.fmt(formatter),
                None => network.fmt(formatter),
            },
            FilterAddress::Range { first, last } => write!(formatter, "{first}-{last}"),
        }
    }
}

impl FilterAddress {
    fn host_address(&self) -> Option<IpAddr> {
        match self {
            FilterAddress::Network(network) if network.prefix_len() == network.max_prefix_len() => {
                Some(network.addr())
            }
            FilterAddress::Any | FilterAddress::Network(_) | FilterAddress::Range { .. } => None,
        }
    }

    fn within(&self, route: &IpNet) -> bool {
        match self {
            FilterAddress::Any => false,
            FilterAddress::Network(network) => route.contains(network),
            FilterAddress::Range { first, last } => route.contains(first) && route.contains(last),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct NetmapJson {
    #[serde(default, deserialize_with = "null_as_empty")]
    packet_filter_rules: Vec<FilterRuleJson>,
    #[serde(default, deserialize_with = "null_as_empty")]
    self_node: SelfNodeJson,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SelfNodeJson {
    #[serde(default, deserialize_with = "null_as_empty")]
    addresses: Vec<IpNet>,
    #[serde(default, deserialize_with = "null_as_empty")]
    primary_routes: Vec<IpNet>,
    #[serde(default, deserialize_with = "null_as_empty")]
    cap_map: SelfCapabilitiesJson,
}

#[derive(Default, Deserialize)]
struct SelfCapabilitiesJson {
    #[serde(rename = "service-host", default, deserialize_with = "null_as_empty")]
    service_hosts: Vec<HashMap<String, Vec<IpAddr>>>,
}

#[derive(Deserialize)]
struct FilterRuleJson {
    #[serde(rename = "SrcIPs", default, deserialize_with = "null_as_empty")]
    source_addresses: Vec<FilterAddress>,
    #[serde(rename = "DstPorts", default, deserialize_with = "null_as_empty")]
    destinations: Vec<NetPortRangeJson>,
}

#[derive(Deserialize)]
struct NetPortRangeJson {
    #[serde(rename = "IP")]
    address: FilterAddress,
    #[serde(rename = "Ports")]
    ports: PortRangeJson,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PortRangeJson {
    first: u16,
    last: u16,
}

impl From<&PortRangeJson> for InboundPorts {
    fn from(ports: &PortRangeJson) -> Self {
        match (ports.first, ports.last) {
            (0, HIGHEST_PORT) => InboundPorts::All,
            (first, last) if first == last => InboundPorts::Single(first),
            (first, last) => InboundPorts::Range { first, last },
        }
    }
}

struct NodeNamesByAddress {
    names: HashMap<IpAddr, String>,
}

impl From<&TailscaleStatusJson> for NodeNamesByAddress {
    fn from(status: &TailscaleStatusJson) -> Self {
        let names = status
            .own_node
            .iter()
            .chain(status.peer.values())
            .flat_map(|node: &TailscaleNodeJson| {
                node.tailscale_ips
                    .iter()
                    .map(|address| (*address, node.short_name()))
            })
            .collect();
        Self { names }
    }
}

impl NodeNamesByAddress {
    fn source_name(&self, source_address: &FilterAddress) -> String {
        source_address
            .host_address()
            .and_then(|host_address| self.names.get(&host_address).cloned())
            .unwrap_or_else(|| source_address.to_string())
    }
}

struct DestinationClassifier<'netmap> {
    own_addresses: Vec<IpAddr>,
    service_names: HashMap<IpAddr, String>,
    primary_routes: &'netmap [IpNet],
}

impl<'netmap> From<&'netmap SelfNodeJson> for DestinationClassifier<'netmap> {
    fn from(self_node: &'netmap SelfNodeJson) -> Self {
        let service_names = self_node
            .cap_map
            .service_hosts
            .iter()
            .flatten()
            .flat_map(|(service_name, service_addresses)| {
                let bare_service_name = service_name
                    .strip_prefix(SERVICE_NAME_PREFIX)
                    .unwrap_or(service_name)
                    .to_owned();
                service_addresses
                    .iter()
                    .map(move |service_address| (*service_address, bare_service_name.clone()))
            })
            .collect();
        Self {
            own_addresses: self_node.addresses.iter().map(IpNet::addr).collect(),
            service_names,
            primary_routes: &self_node.primary_routes,
        }
    }
}

impl DestinationClassifier<'_> {
    fn is_own_address(&self, address: &FilterAddress) -> bool {
        address
            .host_address()
            .is_some_and(|host_address| self.own_addresses.contains(&host_address))
    }

    fn classify(&self, destination: &FilterAddress) -> InboundDestination {
        if *destination == FilterAddress::Any || self.is_own_address(destination) {
            return InboundDestination::ThisMachine;
        }
        if let Some(service_name) = destination
            .host_address()
            .and_then(|host_address| self.service_names.get(&host_address))
        {
            return InboundDestination::HostedService {
                service_name: service_name.clone(),
            };
        }
        self.primary_routes
            .iter()
            .find(|route| destination.within(route))
            .map_or(InboundDestination::ExitNodeInternet, |route| {
                InboundDestination::SubnetRoute {
                    network: route.to_string(),
                }
            })
    }
}

#[derive(Debug, Clone, Hash)]
pub struct TailscaleInboundAccessSource;

impl Source for TailscaleInboundAccessSource {
    type Value = TailscaleInboundAccess;
    type SourceError = Error;

    const NAME: &'static str = "Tailscale packet filter";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        stream::once(ready(program_availability("tailscale"))).map(
            |availability| match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => {
                    Err(Error::Command(finished_commands::Error::NotInstalled {
                        program: "tailscale".to_owned(),
                    }))
                }
                .map(|_: TailscaleInboundAccess| ()),
            },
        )
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for TailscaleInboundAccessSource {
    const POLL_PERIOD: Duration = TAILSCALE_INBOUND_ACCESS_POLLING;

    type PollState = ();

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<TailscaleInboundAccess, Self::SourceError> {
        let status_json = successful_stdout(
            "tailscale",
            Command::new("tailscale")
                .args(["status", "--json"])
                .output()
                .await,
        )?;
        let netmap_json = successful_stdout(
            "tailscale",
            Command::new("tailscale")
                .args(["debug", "netmap"])
                .output()
                .await,
        )?;
        TailscaleInboundAccess::parsed_status_netmap(&status_json, &netmap_json)
    }
}

impl TailscaleInboundAccess {
    fn parsed_status_netmap(status_json: &str, netmap_json: &str) -> Result<Self, Error> {
        let status: TailscaleStatusJson =
            serde_json::from_str(status_json).map_err(|_| Error::Malformed)?;
        let netmap: NetmapJson = serde_json::from_str(netmap_json).map_err(|_| Error::Malformed)?;
        let node_names = NodeNamesByAddress::from(&status);
        let classifier = DestinationClassifier::from(&netmap.self_node);
        let unique_rules: BTreeSet<InboundAccessRule> = netmap
            .packet_filter_rules
            .iter()
            .flat_map(|rule| {
                rule.source_addresses
                    .iter()
                    .filter(|source_address| !classifier.is_own_address(source_address))
                    .flat_map(|source_address| {
                        let source_name = node_names.source_name(source_address);
                        rule.destinations
                            .iter()
                            .map(|destination| InboundAccessRule {
                                source_name: source_name.clone(),
                                destination: classifier.classify(&destination.address),
                                ports: InboundPorts::from(&destination.ports),
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        Ok(Self {
            rules: unique_rules.into_iter().collect(),
        })
    }
}
