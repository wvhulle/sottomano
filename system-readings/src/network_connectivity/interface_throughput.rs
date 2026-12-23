use std::{
    collections::BTreeMap,
    future::ready,
    ops::Add,
    time::{Duration, Instant},
};

use bytesize::ByteSize;
use futures::{Stream, StreamExt};
use udev::Device;
use uom::si::{
    f64::{Information, InformationRate, Time},
    information::byte,
    information_rate::{kilobyte_per_second, megabyte_per_second},
    ratio::ratio,
    time::second,
};

use crate::{
    PolledSource, ReadCadence, Source,
    network_connectivity::{
        network_manager_proxies, network_manager_proxies::Metering, nm_samples,
    },
    source_loops::poll_loop,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SystemBus},
};

const SAMPLE_POLLING: Duration = Duration::from_secs(2);
const NET_SUBSYSTEM: &str = "net";
const VIRTUAL_DEVICES_PREFIX: &[u8] = b"/devices/virtual/";
const BACKGROUND_CHATTER_KB_PER_S: f64 = 10.0;
const SCALE_START_KB_PER_S: f64 = 100.0;
pub const SCALE_END_MB_PER_S: f64 = 125.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkTrafficDirection {
    Upload,
    Download,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Throughput {
    pub interfaces: Vec<String>,
    pub rate: InformationRate,
    pub peak_rate: InformationRate,
    pub direction: NetworkTrafficDirection,
}

#[allow(clippy::cast_possible_truncation)]
#[must_use]
pub fn fraction_of_scale(rate: InformationRate) -> f32 {
    let scale_start = InformationRate::new::<kilobyte_per_second>(SCALE_START_KB_PER_S);
    let scale_end = InformationRate::new::<megabyte_per_second>(SCALE_END_MB_PER_S);
    if rate <= scale_start {
        return 0.0;
    }
    let log_width_of_scale = (scale_end / scale_start).get::<ratio>().ln();
    let log_position_of_rate = (rate / scale_start).get::<ratio>().ln();
    ((log_position_of_rate / log_width_of_scale) as f32).clamp(0.0, 1.0)
}

impl Throughput {
    fn fraction_of_carried(&self, rate: InformationRate) -> f32 {
        if self.interfaces.is_empty() {
            return 0.0;
        }
        fraction_of_scale(rate)
    }

    #[must_use]
    pub fn current_fraction(&self) -> f32 {
        self.fraction_of_carried(self.rate)
    }

    #[must_use]
    pub fn peak_fraction(&self) -> f32 {
        self.fraction_of_carried(self.peak_rate)
    }

    #[must_use]
    pub fn link_usage(&self) -> LinkUsage {
        if self.peak_rate
            <= InformationRate::new::<kilobyte_per_second>(BACKGROUND_CHATTER_KB_PER_S)
        {
            LinkUsage::Idle
        } else {
            LinkUsage::Carrying
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceThroughput {
    pub down: Throughput,
    pub up: Throughput,
    pub metering: Metering,
    pub cumulative_counters: BTreeMap<String, InterfaceByteCounters>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ThroughputUplink {
    pub interfaces: Vec<String>,
    pub metering: Metering,
}

#[derive(Debug, Clone, Hash)]
pub struct ThroughputUplinkSource {
    pub system_bus: SystemBus,
}

impl Source for ThroughputUplinkSource {
    type Value = ThroughputUplink;
    type SourceError = BusReadError;

    const NAME: &'static str = "Uplink interfaces";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<ThroughputUplink, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        nm_samples(
            system_bus.connection,
            network_manager_proxies::UPLINK_PROPERTIES,
            network_manager_proxies::uplink,
        )
        .map(|uplink| match uplink {
            Ok(uplink) => Ok(ThroughputUplink {
                interfaces: physical(&uplink.activated_interfaces),
                metering: uplink.metering,
            }),
            Err(BusReadError::Absent) => Ok(ThroughputUplink::default()),
            Err(read_failure) => Err(read_failure),
        })
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

#[derive(Debug, Clone, Hash)]
pub struct InterfaceThroughputSource {
    pub uplink: ThroughputUplink,
}

impl Source for InterfaceThroughputSource {
    type Value = InterfaceThroughput;
    type SourceError = BusReadError;

    const NAME: &'static str = "Network throughput";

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

impl PolledSource for InterfaceThroughputSource {
    const POLL_PERIOD: Duration = SAMPLE_POLLING;

    type PollState = ThroughputSampler;

    fn poll(
        &self,
        sampler: &mut ThroughputSampler,
    ) -> impl Future<Output = Result<InterfaceThroughput, Self::SourceError>> + Send {
        let uplink = &self.uplink;
        let current = capture(&uplink.interfaces);
        let (rates, peak) = match sampler {
            ThroughputSampler::Unsampled => (Rates::default(), Rates::default()),
            ThroughputSampler::Sampled { latest, peak, .. } => {
                let rates = current.rates_since(latest);
                (rates, peak.raised_by(rates))
            }
        };
        let throughput = samples(&current, rates, peak, uplink.metering);
        *sampler = ThroughputSampler::Sampled {
            latest: current,
            peak,
        };
        ready(Ok(throughput))
    }
}

#[derive(Default)]
pub enum ThroughputSampler {
    #[default]
    Unsampled,
    Sampled {
        latest: Sample,
        peak: Rates,
    },
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct InterfaceByteCounters {
    pub received: ByteSize,
    pub sent: ByteSize,
}

pub struct Sample {
    counters: BTreeMap<String, InterfaceByteCounters>,
    at: Instant,
}

#[derive(Default, Clone, Copy)]
pub struct Rates {
    rx: InformationRate,
    tx: InformationRate,
}

impl Rates {
    fn combine(
        self,
        other: Self,
        join: impl Fn(InformationRate, InformationRate) -> InformationRate,
    ) -> Self {
        Self {
            rx: join(self.rx, other.rx),
            tx: join(self.tx, other.tx),
        }
    }

    fn raised_by(self, other: Self) -> Self {
        self.combine(other, InformationRate::max)
    }
}

impl Add for Rates {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        self.combine(other, Add::add)
    }
}

fn capture(interfaces: &[String]) -> Sample {
    Sample {
        counters: interfaces
            .iter()
            .map(|interface| (interface.clone(), read_counters(interface)))
            .collect(),
        at: Instant::now(),
    }
}

impl Sample {
    fn rates_since(&self, previous: &Self) -> Rates {
        let elapsed = self
            .at
            .checked_duration_since(previous.at)
            .expect("samples are taken in order");
        if elapsed.as_millis() == 0 {
            return Rates::default();
        }
        self.counters
            .iter()
            .filter_map(|(interface, now)| {
                Some((interface, now, previous.counters.get(interface)?))
            })
            .filter_map(|(interface, now, was)| {
                let interface_rates = per_second(now.received, was.received, elapsed)
                    .zip(per_second(now.sent, was.sent, elapsed))
                    .map(|(rx, tx)| Rates { rx, tx });
                if interface_rates.is_none() {
                    tracing::debug!(%interface, "interface throughput: byte counters went back after a reset, skipping this sample");
                }
                interface_rates
            })
            .fold(Rates::default(), Add::add)
    }
}

fn samples(current: &Sample, rates: Rates, peak: Rates, metering: Metering) -> InterfaceThroughput {
    let interfaces: Vec<String> = current.counters.keys().cloned().collect();
    InterfaceThroughput {
        down: Throughput {
            interfaces: interfaces.clone(),
            rate: rates.rx,
            peak_rate: peak.rx,
            direction: NetworkTrafficDirection::Download,
        },
        up: Throughput {
            interfaces,
            rate: rates.tx,
            peak_rate: peak.tx,
            direction: NetworkTrafficDirection::Upload,
        },
        metering,
        cumulative_counters: current.counters.clone(),
    }
}

fn per_second(now: ByteSize, was: ByteSize, elapsed: Duration) -> Option<InformationRate> {
    let transferred_bytes = now.as_u64().checked_sub(was.as_u64())?;
    let transferred = Information::new::<byte>(transferred_bytes as f64);
    Some((transferred / Time::new::<second>(elapsed.as_secs_f64())).into())
}

fn read_counters(interface: &str) -> InterfaceByteCounters {
    let net_device = Device::from_subsystem_sysname(NET_SUBSYSTEM.to_owned(), interface.to_owned())
        .inspect_err(|lookup_failure| {
            tracing::debug!(%interface, error = %lookup_failure, "interface throughput: interface not found");
        })
        .ok();
    let counter = |file: &str| {
        let Some(counter_text) = net_device.as_ref().and_then(|device| {
            device
                .attribute_value(format!("statistics/{file}"))
                .and_then(|value| value.to_str())
        }) else {
            tracing::debug!(%interface, %file, "interface throughput: counter unreadable");
            return ByteSize::default();
        };
        match counter_text.trim().parse::<u64>() {
            Ok(byte_count) => ByteSize::b(byte_count),
            Err(parse_failure) => {
                tracing::warn!(%interface, %file, error = %parse_failure, "interface throughput: invalid counter");
                ByteSize::default()
            }
        }
    };
    InterfaceByteCounters {
        received: counter("rx_bytes"),
        sent: counter("tx_bytes"),
    }
}

fn physical(interfaces: &[String]) -> Vec<String> {
    interfaces
        .iter()
        .filter(|interface| {
            Device::from_subsystem_sysname(NET_SUBSYSTEM.to_owned(), (*interface).clone())
                .is_ok_and(|device| {
                    !device
                        .devpath()
                        .as_encoded_bytes()
                        .starts_with(VIRTUAL_DEVICES_PREFIX)
                })
        })
        .cloned()
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkUsage {
    Idle,
    Carrying,
}
