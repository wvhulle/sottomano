use std::{collections::BTreeMap, mem, net::SocketAddr, time::Duration};

use futures::{
    Stream, StreamExt,
    stream::{self},
};

use crate::{
    PolledSource, ReadCadence, Source,
    network_connectivity::{
        icmp_echo_probes::{
            LatencyProbeError, PROBE_POLLING, ProbeOutcome, ProbeWindow, echo_round_trip,
            probe_address,
        },
        network_manager_proxies::{self, DeviceGateway},
        nm_samples,
    },
    source_loops::poll_loop,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SystemBus},
};

const GATEWAY_PROBES_IN_FLIGHT: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayLatency {
    pub interface: String,
    pub window: ProbeWindow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayLatencies {
    pub gateways: Vec<GatewayLatency>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct RoutedGateways {
    pub gateways: Vec<DeviceGateway>,
}

#[derive(Debug, Clone, Hash)]
pub struct RoutedGatewaysSource {
    pub system_bus: SystemBus,
}

impl Source for RoutedGatewaysSource {
    type Value = RoutedGateways;
    type SourceError = BusReadError;

    const NAME: &'static str = "Routers";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<RoutedGateways, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        nm_samples(
            system_bus.connection,
            network_manager_proxies::GATEWAY_PROPERTIES,
            network_manager_proxies::device_gateways,
        )
        .map(|listed_gateways| listed_gateways.map(|gateways| RoutedGateways { gateways }))
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

#[derive(Debug, Clone, Hash)]
pub struct GatewayLatenciesSource {
    pub routed: RoutedGateways,
}

impl Source for GatewayLatenciesSource {
    type Value = GatewayLatencies;
    type SourceError = LatencyProbeError;

    const NAME: &'static str = "Router latency";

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

impl PolledSource for GatewayLatenciesSource {
    const POLL_PERIOD: Duration = PROBE_POLLING;

    type PollState = GatewayProber;

    async fn poll(
        &self,
        prober: &mut GatewayProber,
    ) -> Result<GatewayLatencies, Self::SourceError> {
        let routed = &self.routed;
        prober.retarget(routed.gateways.clone());
        prober.probe_round().await
    }
}

#[derive(Default)]
pub struct GatewayProber {
    windows: BTreeMap<DeviceGateway, ProbeWindow>,
    next_sequence: u16,
}

impl GatewayProber {
    fn retarget(&mut self, gateways: Vec<DeviceGateway>) {
        let mut previous_windows = mem::take(&mut self.windows);
        self.windows = gateways
            .into_iter()
            .map(|device_gateway| {
                let window = previous_windows
                    .remove(&device_gateway)
                    .unwrap_or_else(|| ProbeWindow::empty(device_gateway.gateway));
                (device_gateway, window)
            })
            .collect();
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "icmp echo sequence numbers wrap around by design"
    )]
    async fn probe_round(&mut self) -> Result<GatewayLatencies, LatencyProbeError> {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.wrapping_add(1);
        let probe_targets: Vec<SocketAddr> = self
            .windows
            .keys()
            .map(|device_gateway| probe_address(device_gateway.gateway, &device_gateway.interface))
            .collect();
        let outcomes: Vec<Result<ProbeOutcome, LatencyProbeError>> = stream::iter(probe_targets)
            .map(|probe_target| echo_round_trip(probe_target, sequence))
            .buffered(GATEWAY_PROBES_IN_FLIGHT)
            .collect()
            .await;
        let outcomes = match outcomes.into_iter().collect::<Result<Vec<_>, _>>() {
            Ok(outcomes) => outcomes,
            Err(failure) => {
                return Err(failure);
            }
        };
        for (window, outcome) in self.windows.values_mut().zip(outcomes) {
            *window = window.clone().recorded(outcome);
        }
        Ok(GatewayLatencies {
            gateways: self
                .windows
                .iter()
                .map(|(device_gateway, window)| GatewayLatency {
                    interface: device_gateway.interface.clone(),
                    window: window.clone(),
                })
                .collect(),
        })
    }
}
