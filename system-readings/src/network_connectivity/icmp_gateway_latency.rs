use std::{collections::BTreeMap, mem, net::SocketAddr, pin::Pin};

use futures::{
    Stream, StreamExt,
    stream::{self, select},
};

use crate::{
    SnapshotDelivery, SnapshotSource,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling, SnapshotDeliveryStreams},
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

impl SnapshotSource for GatewayLatencies {
    type Error = LatencyProbeError;
    type StreamInputs = SystemBus;

    const NAME: &'static str = "Router latency";

    fn delivery_stream(system_bus: SystemBus) -> impl Stream<Item = SnapshotDelivery<Self>> + Send {
        let gateway_changes = nm_samples(
            system_bus.connection,
            network_manager_proxies::GATEWAY_PROPERTIES,
            network_manager_proxies::device_gateways,
        )
        .map(|gateway_sample| match gateway_sample {
            Ok(gateways) => ProbeEvent::GatewaysChanged(gateways),
            Err(listing_error) => ProbeEvent::GatewayListingFailed(listing_error),
        });
        let ticks = PROBE_POLLING.poll_ticks().map(ProbeEvent::Tick);
        let probe_events: Pin<Box<dyn Stream<Item = ProbeEvent> + Send>> =
            Box::pin(select(gateway_changes, ticks));
        stream::unfold(
            (probe_events, GatewayProber::default()),
            |(mut probe_events, mut prober)| async move {
                loop {
                    match probe_events.next().await? {
                        ProbeEvent::GatewaysChanged(gateways) => prober.retarget(gateways),
                        ProbeEvent::GatewayListingFailed(listing_error) => {
                            prober.retarget(Vec::new());
                            let delivery = match listing_error {
                                BusReadError::Absent => SnapshotDelivery::SourceUnavailable,
                                listing_failure => SnapshotDelivery::SnapshotDelivered {
                                    snapshot_fetch: Err(LatencyProbeError::GatewayListing(
                                        listing_failure.to_string(),
                                    )),
                                    delivery_cadence: DeliveryCadence::PeriodicPolling(
                                        PROBE_POLLING,
                                    ),
                                },
                            };
                            return Some((delivery, (probe_events, prober)));
                        }
                        ProbeEvent::Tick(polling) => {
                            let delivery = prober.probe_round(polling).await;
                            return Some((delivery, (probe_events, prober)));
                        }
                    }
                }
            },
        )
        .repeats_as_unchanged()
    }
}

enum ProbeEvent {
    GatewaysChanged(Vec<DeviceGateway>),
    GatewayListingFailed(BusReadError),
    Tick(PeriodicPolling),
}

#[derive(Default)]
struct GatewayProber {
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
    async fn probe_round(
        &mut self,
        polling: PeriodicPolling,
    ) -> SnapshotDelivery<GatewayLatencies> {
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
                return SnapshotDelivery::SnapshotDelivered {
                    snapshot_fetch: Err(failure),
                    delivery_cadence: DeliveryCadence::PeriodicPolling(polling),
                };
            }
        };
        for (window, outcome) in self.windows.values_mut().zip(outcomes) {
            *window = window.clone().recorded(outcome);
        }
        SnapshotDelivery::SnapshotDelivered {
            snapshot_fetch: Ok(GatewayLatencies {
                gateways: self
                    .windows
                    .iter()
                    .map(|(device_gateway, window)| GatewayLatency {
                        interface: device_gateway.interface.clone(),
                        window: window.clone(),
                    })
                    .collect(),
            }),
            delivery_cadence: DeliveryCadence::PeriodicPolling(polling),
        }
    }
}
