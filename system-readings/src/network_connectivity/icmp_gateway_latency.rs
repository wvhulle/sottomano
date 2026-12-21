use std::{collections::BTreeMap, mem, net::SocketAddr, time::Duration};

use futures::{
    StreamExt,
    stream::{
        FusedStream, {self},
    },
};

use crate::{
    PolledSource, PushedSource, Source,
    network_connectivity::{
        icmp_echo_probes::{
            LatencyProbeError, PROBE_POLLING, ProbeOutcome, ProbeWindow, echo_round_trip,
            probe_address,
        },
        network_manager_proxies::{self, DeviceGateway},
        nm_samples,
    },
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

impl Source for RoutedGateways {
    type SourceError = BusReadError;
    type SourceInputs = SystemBus;

    const NAME: &'static str = "Routers";
}

impl PushedSource for RoutedGateways {
    fn pushed_values(
        system_bus: SystemBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        nm_samples(
            system_bus.connection,
            network_manager_proxies::GATEWAY_PROPERTIES,
            network_manager_proxies::device_gateways,
        )
        .map(|listed_gateways| listed_gateways.map(|gateways| RoutedGateways { gateways }))
        .fuse()
    }
}

impl Source for GatewayLatencies {
    type SourceError = LatencyProbeError;
    type SourceInputs = RoutedGateways;

    const NAME: &'static str = "Router latency";
}

impl PolledSource for GatewayLatencies {
    const POLL_PERIOD: Duration = PROBE_POLLING;

    type PollState = GatewayProber;

    async fn poll(
        routed: &Self::SourceInputs,
        prober: &mut GatewayProber,
    ) -> Result<Self, Self::SourceError> {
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
