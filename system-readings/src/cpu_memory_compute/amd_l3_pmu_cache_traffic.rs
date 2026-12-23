use std::{io, thread, time::Duration};

use futures::{Stream, StreamExt, stream};
use perf_event::{Builder, Counter, events::Dynamic};
use tokio::task::spawn_blocking;
use udev::Device;
use uom::si::{f64::Ratio, ratio::ratio};

use super::cpu_topology::cpulist;
use crate::{
    PolledSource, ReadCadence, Source,
    backing_service_availability::Availability,
    blocking_background_work::blocking_poll,
    source_loops::poll_loop,
    system_protocol_clients::{
        sysfs_attribute_reads::{FileReadError, KernelReportError},
        udev_device_attributes::DeviceAttributes,
    },
};

const L3_CACHE_TRAFFIC_POLLING: Duration = Duration::from_secs(3);

const L3_PMU: &str = "amd_l3";
const L3_LOOKUP_STATE_EVENT: u64 = 0x04;
const ALL_L3_LOOKUPS_UMASK: u64 = 0xff;
const L3_MISS_UMASK: u64 = 0x01;
const SAMPLE_GAP: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, PartialEq)]
pub struct L3CacheTraffic {
    pub caches: Vec<SharedCacheTraffic>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SharedCacheTraffic {
    pub counted_on_cpu: u32,
    pub lookups_per_second: f64,
    pub hit_rate: Ratio,
}

#[derive(Debug, Clone, Hash)]
pub struct L3CacheTrafficSource;

impl Source for L3CacheTrafficSource {
    type Value = L3CacheTraffic;
    type SourceError = FileReadError;

    const NAME: &'static str = "L3 cache traffic";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let countable = async {
            match spawn_blocking(read_l3_cache_traffic).await {
                Ok(Ok(_)) => Availability::Available,
                Ok(Err(_)) | Err(_) => Availability::Unavailable,
            }
        };
        stream::once(countable).map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(FileReadError::Missing("L3 cache event counter")),
        })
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

impl PolledSource for L3CacheTrafficSource {
    const POLL_PERIOD: Duration = L3_CACHE_TRAFFIC_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<L3CacheTraffic, Self::SourceError> {
        blocking_poll(read_l3_cache_traffic).await
    }
}

struct LookupCounters {
    cpu: u32,
    lookups: Counter,
    misses: Counter,
}

impl LookupCounters {
    fn open(cpu: u32) -> io::Result<Self> {
        let counter = |umask: u64| -> io::Result<Counter> {
            let event = Dynamic::builder(L3_PMU)?
                .field("event", L3_LOOKUP_STATE_EVENT)
                .and_then(|builder| builder.field("umask", umask))
                .map_err(io::Error::other)?
                .build()
                .map_err(io::Error::other)?;
            let mut counter = Builder::new(event)
                .one_cpu(cpu as usize)
                .any_pid()
                .include_kernel()
                .include_hv()
                .build()?;
            counter.enable()?;
            Ok(counter)
        };
        Ok(LookupCounters {
            cpu,
            lookups: counter(ALL_L3_LOOKUPS_UMASK)?,
            misses: counter(L3_MISS_UMASK)?,
        })
    }

    fn traffic(mut self, gap: Duration) -> io::Result<SharedCacheTraffic> {
        let lookups = self.lookups.read()? as f64;
        let misses = self.misses.read()? as f64;
        Ok(SharedCacheTraffic {
            counted_on_cpu: self.cpu,
            lookups_per_second: lookups / gap.as_secs_f64(),
            hit_rate: Ratio::new::<ratio>(if lookups > 0.0 {
                1.0 - misses / lookups
            } else {
                1.0
            }),
        })
    }
}

fn read_l3_cache_traffic() -> Result<L3CacheTraffic, FileReadError> {
    let counting_cpus =
        Device::from_subsystem_sysname("event_source".to_owned(), L3_PMU.to_owned())
            .inspect_err(|lookup_failure| {
                tracing::debug!(error = %lookup_failure, "l3 cache traffic: amd_l3 pmu not found");
            })
            .ok()
            .and_then(|pmu| pmu.attribute_text("cpumask"))
            .ok_or(KernelReportError::L3PmuAbsent)?;
    let counters = cpulist(&counting_cpus)
        .map(LookupCounters::open)
        .collect::<io::Result<Vec<_>>>()
        .map_err(|failure| FileReadError::Unreadable(format!("{L3_PMU}: {failure}")))?;
    thread::sleep(SAMPLE_GAP);
    let caches = counters
        .into_iter()
        .map(|counters| counters.traffic(SAMPLE_GAP))
        .collect::<io::Result<Vec<_>>>()
        .map_err(|failure| FileReadError::Unreadable(format!("{L3_PMU}: {failure}")))?;
    Ok(L3CacheTraffic { caches })
}
