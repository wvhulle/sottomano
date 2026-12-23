use sottomano_surfaces::{
    hover_cards::{latest_source_value::LatestSourceValue, value_cells::LabeledValue},
    localized_text::localized_quantities::{DisplayUnit, Quantity},
};
use sottomano_system_readings::cpu_memory_compute::{
    amd_l3_pmu_cache_traffic::L3CacheTrafficSource,
    cpu_clock_frequency::{CpuClock, CpuClockSource, PreferredCoreRank},
    cpu_core_loads::CpuCoreLoadsSource,
    cpu_temperature::CpuTemperatureSource,
    cpu_topology::CoreGroup,
};

const LOOKUPS_PER_MILLION: f64 = 1_000_000.0;

#[derive(Clone, Copy)]
pub struct ChipletLiveState<'group> {
    pub clock: &'group LatestSourceValue<CpuClockSource>,
    pub cache_traffic: &'group LatestSourceValue<L3CacheTrafficSource>,
}

impl ChipletLiveState<'_> {
    pub fn title(&self, group: &CoreGroup) -> String {
        match self.scheduler_preference(group) {
            SchedulerPreference::Preferred => format!("{} ★", group.role.title()),
            SchedulerPreference::Ordinary => group.role.title(),
        }
    }

    fn scheduler_preference(&self, group: &CoreGroup) -> SchedulerPreference {
        let Some(clock) = self.clock.get() else {
            return SchedulerPreference::Ordinary;
        };
        let ranks: Vec<u32> = clock
            .topology
            .core_groups
            .iter()
            .filter_map(|other| highest_preference_rank(clock, other))
            .collect();
        let differ = ranks.iter().any(|rank| Some(rank) != ranks.first());
        if differ
            && highest_preference_rank(clock, group)
                .is_some_and(|rank| ranks.iter().all(|other| *other <= rank))
        {
            SchedulerPreference::Preferred
        } else {
            SchedulerPreference::Ordinary
        }
    }

    pub fn cache_traffic_facts(&self, group: &CoreGroup) -> Vec<LabeledValue> {
        self.cache_traffic
            .get()
            .into_iter()
            .flat_map(|traffic| traffic.caches.iter())
            .filter(|cache| group.contains(cache.counted_on_cpu))
            .flat_map(|cache| {
                [
                    LabeledValue::new("L3 hits", Quantity::share(cache.hit_rate)),
                    LabeledValue::new(
                        "L3 lookups",
                        Quantity::measured(
                            cache.lookups_per_second / LOOKUPS_PER_MILLION,
                            DisplayUnit::MillionsPerSecond,
                            0,
                        ),
                    ),
                ]
            })
            .collect()
    }
}

fn highest_preference_rank(clock: &CpuClock, group: &CoreGroup) -> Option<u32> {
    clock
        .cores
        .iter()
        .filter(|core| group.contains(core.core))
        .filter_map(|core| match core.preference_rank {
            PreferredCoreRank::Ranked(rank) => Some(rank),
            PreferredCoreRank::NotRanked => None,
        })
        .max()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SchedulerPreference {
    Preferred,
    Ordinary,
}

#[derive(Clone, Copy)]
pub struct CoreLoadsFromParent<'group> {
    pub core_loads: &'group LatestSourceValue<CpuCoreLoadsSource>,
    pub live: ChipletLiveState<'group>,
}

#[derive(Clone, Copy)]
pub struct CpuTemperatureFromParent<'group> {
    pub temperature: &'group LatestSourceValue<CpuTemperatureSource>,
    pub live: ChipletLiveState<'group>,
}
