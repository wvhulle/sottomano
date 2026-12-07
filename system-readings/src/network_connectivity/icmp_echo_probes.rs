use std::{
    collections::VecDeque,
    fmt::{Display, Formatter, Result as FmtResult},
    fs, io,
    net::{IpAddr, SocketAddr, SocketAddrV6, UdpSocket as StdUdpSocket},
    path::Path,
    time::{Duration, Instant},
};

use rustix::net::{AddressFamily, SocketFlags, SocketType, ipproto, socket_with};
use tokio::{net::UdpSocket, time::timeout};
use uom::si::{f64::Ratio, ratio::ratio};

use crate::{SourcePresence, delivery_cadence_drivers::PeriodicPolling};

pub const PROBE_POLLING: PeriodicPolling = PeriodicPolling::every(Duration::from_secs(5));
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const WINDOW_PROBES: usize = 20;
const ICMPV4_ECHO_REQUEST: u8 = 8;
const ICMPV4_ECHO_REPLY: u8 = 0;
const ICMPV6_ECHO_REQUEST: u8 = 128;
const ICMPV6_ECHO_REPLY: u8 = 129;
const ECHO_PAYLOAD: &[u8] = b"sottomano";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeOutcome {
    Answered(Duration),
    Lost,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeWindow {
    pub host: IpAddr,
    pub outcomes: VecDeque<ProbeOutcome>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LatencyProbeError {
    NetworkManagerAbsent,
    IcmpSocketDenied(String),
    GatewayListing(String),
}

impl Display for LatencyProbeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            LatencyProbeError::NetworkManagerAbsent => {
                write!(formatter, "network manager is not running")
            }
            LatencyProbeError::IcmpSocketDenied(detail) => write!(
                formatter,
                "cannot open an unprivileged ICMP socket ({detail}); check \
                 net.ipv4.ping_group_range"
            ),
            LatencyProbeError::GatewayListing(detail) => {
                write!(
                    formatter,
                    "cannot list routers from network manager: {detail}"
                )
            }
        }
    }
}

impl ProbeWindow {
    #[must_use]
    pub fn empty(host: IpAddr) -> Self {
        Self {
            host,
            outcomes: VecDeque::new(),
        }
    }

    #[must_use]
    pub fn recorded(mut self, outcome: ProbeOutcome) -> Self {
        self.outcomes.push_back(outcome);
        if self.outcomes.len() > WINDOW_PROBES {
            self.outcomes.pop_front();
        }
        self
    }

    fn answered_round_trips(&self) -> impl Iterator<Item = Duration> + '_ {
        self.outcomes.iter().filter_map(|outcome| match outcome {
            ProbeOutcome::Answered(round_trip) => Some(*round_trip),
            ProbeOutcome::Lost => None,
        })
    }

    #[must_use]
    pub fn latest_outcome(&self) -> Option<ProbeOutcome> {
        self.outcomes.back().copied()
    }

    #[must_use]
    pub fn median_round_trip(&self) -> Option<Duration> {
        let mut round_trips: Vec<Duration> = self.answered_round_trips().collect();
        round_trips.sort_unstable();
        round_trips.get(round_trips.len() / 2).copied()
    }

    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn loss_share(&self) -> Ratio {
        if self.outcomes.is_empty() {
            return Ratio::new::<ratio>(0.0);
        }
        let lost_count = self
            .outcomes
            .iter()
            .filter(|outcome| **outcome == ProbeOutcome::Lost)
            .count();
        Ratio::new::<ratio>(lost_count as f64 / self.outcomes.len() as f64)
    }
}

#[must_use]
pub fn probe_address(host: IpAddr, interface: &str) -> SocketAddr {
    match host {
        IpAddr::V6(address) if address.is_unicast_link_local() => {
            scoped_probe_address(host, interface_index(interface))
        }
        host => SocketAddr::new(host, 0),
    }
}

#[must_use]
pub fn scoped_probe_address(host: IpAddr, interface_index: u32) -> SocketAddr {
    match host {
        IpAddr::V6(address) if address.is_unicast_link_local() => {
            SocketAddr::V6(SocketAddrV6::new(address, 0, 0, interface_index))
        }
        host => SocketAddr::new(host, 0),
    }
}

fn interface_index(interface: &str) -> u32 {
    let index_path = Path::new("/sys/class/net").join(interface).join("ifindex");
    let index_text = match fs::read_to_string(&index_path) {
        Ok(index_text) => index_text,
        Err(read_failure) => {
            tracing::debug!(
                "latency probe: cannot read {}: {read_failure}",
                index_path.display()
            );
            return 0;
        }
    };
    index_text.trim().parse().unwrap_or_else(|parse_failure| {
        tracing::warn!(
            "latency probe: invalid interface index {index_text:?} for {interface}: \
             {parse_failure}"
        );
        0
    })
}

pub async fn echo_round_trip(
    target: SocketAddr,
    sequence: u16,
) -> Result<ProbeOutcome, LatencyProbeError> {
    let (domain, protocol, request_kind, reply_kind) = match target {
        SocketAddr::V4(_) => (
            AddressFamily::INET,
            ipproto::ICMP,
            ICMPV4_ECHO_REQUEST,
            ICMPV4_ECHO_REPLY,
        ),
        SocketAddr::V6(_) => (
            AddressFamily::INET6,
            ipproto::ICMPV6,
            ICMPV6_ECHO_REQUEST,
            ICMPV6_ECHO_REPLY,
        ),
    };
    let icmp_socket = socket_with(
        domain,
        SocketType::DGRAM,
        SocketFlags::NONBLOCK | SocketFlags::CLOEXEC,
        Some(protocol),
    )
    .map_err(io::Error::from)
    .and_then(|icmp_socket| UdpSocket::from_std(StdUdpSocket::from(icmp_socket)))
    .map_err(|denied| LatencyProbeError::IcmpSocketDenied(denied.to_string()))?;
    let exchange = async {
        icmp_socket.connect(target).await?;
        let sent_at = Instant::now();
        icmp_socket
            .send(&echo_request(request_kind, sequence))
            .await?;
        let mut reply_buffer = [0_u8; 256];
        loop {
            let received_length = icmp_socket.recv(&mut reply_buffer).await?;
            if echo_reply_sequence(&reply_buffer[..received_length], reply_kind) == Some(sequence) {
                return Ok::<Duration, io::Error>(
                    Instant::now()
                        .checked_duration_since(sent_at)
                        .expect("an echo reply arrives after its request was sent"),
                );
            }
        }
    };
    Ok(match timeout(PROBE_TIMEOUT, exchange).await {
        Ok(Ok(round_trip)) => ProbeOutcome::Answered(round_trip),
        Ok(Err(_)) | Err(_) => ProbeOutcome::Lost,
    })
}

fn echo_request(request_kind: u8, sequence: u16) -> Vec<u8> {
    let [sequence_high, sequence_low] = sequence.to_be_bytes();
    [request_kind, 0, 0, 0, 0, 0, sequence_high, sequence_low]
        .into_iter()
        .chain(ECHO_PAYLOAD.iter().copied())
        .collect()
}

fn echo_reply_sequence(reply_bytes: &[u8], reply_kind: u8) -> Option<u16> {
    match reply_bytes {
        [kind, _, _, _, _, _, sequence_high, sequence_low, ..] if *kind == reply_kind => {
            Some(u16::from_be_bytes([*sequence_high, *sequence_low]))
        }
        _ => None,
    }
}

impl From<LatencyProbeError> for SourcePresence {
    fn from(failure: LatencyProbeError) -> Self {
        match failure {
            LatencyProbeError::NetworkManagerAbsent => SourcePresence::Absent,
            _ => SourcePresence::Present,
        }
    }
}
