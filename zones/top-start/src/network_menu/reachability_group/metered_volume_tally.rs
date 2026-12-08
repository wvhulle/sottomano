use std::{
    collections::BTreeMap,
    mem,
    time::{Duration, Instant},
};

use bytesize::ByteSize;
use sottomano_system_readings::{
    network_connectivity::{
        interface_throughput::{InterfaceByteCounters, InterfaceThroughput},
        network_manager_proxies::Metering,
    },
    restarting_counters::count_since_counter_restart,
};

use super::sqlite_daily_metered_traffic::{MeteredVolumeTotals, TransferTotals};

const SAVE_INTERVAL: Duration = Duration::from_mins(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StoredTotals {
    NotLoaded,
    Loading,
    Loaded {
        totals: MeteredVolumeTotals,
        last_saved_at: Instant,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TallyFollowUp {
    Nothing,
    LoadTotals,
    SaveUnsaved(TransferTotals),
}

#[derive(Debug)]
pub struct MeteredVolumeTally {
    previous_counters: BTreeMap<String, InterfaceByteCounters>,
    unsaved: TransferTotals,
    stored: StoredTotals,
}

impl Default for MeteredVolumeTally {
    fn default() -> Self {
        Self {
            previous_counters: BTreeMap::new(),
            unsaved: TransferTotals::default(),
            stored: StoredTotals::NotLoaded,
        }
    }
}

fn counter_growth(now: ByteSize, was: ByteSize) -> ByteSize {
    ByteSize::b(count_since_counter_restart(
        "metered interface bytes",
        now.as_u64(),
        was.as_u64(),
    ))
}

fn transferred_between(
    previous_counters: &BTreeMap<String, InterfaceByteCounters>,
    current_counters: &BTreeMap<String, InterfaceByteCounters>,
) -> TransferTotals {
    current_counters
        .iter()
        .filter_map(|(interface, now)| Some((now, previous_counters.get(interface)?)))
        .map(|(now, was)| TransferTotals {
            received: counter_growth(now.received, was.received),
            sent: counter_growth(now.sent, was.sent),
        })
        .fold(TransferTotals::default(), |summed, transferred| {
            summed + transferred
        })
}

impl MeteredVolumeTally {
    pub fn observe(&mut self, throughput: &InterfaceThroughput, now: Instant) -> TallyFollowUp {
        let transferred =
            transferred_between(&self.previous_counters, &throughput.cumulative_counters);
        self.previous_counters
            .clone_from(&throughput.cumulative_counters);
        if throughput.metering == Metering::Unmetered {
            return TallyFollowUp::Nothing;
        }
        self.unsaved = self.unsaved + transferred;
        match self.stored {
            StoredTotals::NotLoaded => {
                self.stored = StoredTotals::Loading;
                TallyFollowUp::LoadTotals
            }
            StoredTotals::Loaded {
                totals,
                last_saved_at,
            } if now
                .checked_duration_since(last_saved_at)
                .expect("totals were saved at an earlier shell clock reading")
                >= SAVE_INTERVAL
                && self.unsaved != TransferTotals::default() =>
            {
                let saving = mem::take(&mut self.unsaved);
                self.stored = StoredTotals::Loaded {
                    totals: totals.with_unsaved(saving),
                    last_saved_at: now,
                };
                TallyFollowUp::SaveUnsaved(saving)
            }
            StoredTotals::Loading | StoredTotals::Loaded { .. } => TallyFollowUp::Nothing,
        }
    }

    pub fn totals_loaded(&mut self, loaded: MeteredVolumeTotals, now: Instant) {
        let last_saved_at = match self.stored {
            StoredTotals::Loaded { last_saved_at, .. } => last_saved_at,
            StoredTotals::NotLoaded | StoredTotals::Loading => now,
        };
        self.stored = StoredTotals::Loaded {
            totals: loaded,
            last_saved_at,
        };
    }

    #[must_use]
    pub fn displayed_totals(&self) -> Option<MeteredVolumeTotals> {
        match self.stored {
            StoredTotals::Loaded { totals, .. } => Some(totals.with_unsaved(self.unsaved)),
            StoredTotals::NotLoaded | StoredTotals::Loading => None,
        }
    }
}
