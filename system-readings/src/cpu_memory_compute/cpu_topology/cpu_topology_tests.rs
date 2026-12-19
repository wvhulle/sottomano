use uom::si::{frequency::megahertz, information::mebibyte};

use super::*;

fn cache(level: u32, mebibytes: f64, sharing_cpus: RangeInclusive<u32>) -> SharedCache {
    SharedCache {
        level,
        size: Information::new::<mebibyte>(mebibytes),
        sharing_cpus: sharing_cpus.collect(),
    }
}

fn cpus(
    indices: RangeInclusive<u32>,
    design: &CoreDesign,
    last_level_cache: &SharedCache,
    peak_megahertz: f64,
) -> Vec<LogicalCpu> {
    indices
        .map(|index| LogicalCpu {
            index,
            design: design.clone(),
            last_level_cache: LastLevelCache::Shared(last_level_cache.clone()),
            peak_clock: PeakClock::Reported(Frequency::new::<megahertz>(peak_megahertz)),
            thread_siblings: vec![index],
        })
        .collect()
}

fn arm_part(part: &str, capacity: u32) -> CoreDesign {
    CoreDesign::ArmCorePart {
        part: part.to_owned(),
        capacity,
    }
}

#[derive(Debug, PartialEq)]
struct RoleCpus {
    role: CoreRole,
    logical_cpus: Vec<u32>,
}

fn roles(topology: &CpuTopology) -> Vec<RoleCpus> {
    topology
        .core_groups
        .iter()
        .map(|group| RoleCpus {
            role: group.role,
            logical_cpus: group.logical_cpus().collect(),
        })
        .collect()
}

#[test]
fn intel_efficient_cores_outside_the_l3_form_a_low_power_island() {
    let topology = CpuTopology::from(
        [
            cpus(
                0..=3,
                &CoreDesign::IntelPerformanceCore,
                &cache(3, 12.0, 0..=3),
                4800.0,
            ),
            cpus(
                4..=7,
                &CoreDesign::IntelEfficientCore,
                &cache(2, 4.0, 4..=7),
                3700.0,
            ),
        ]
        .concat()
        .as_slice(),
    );
    assert_eq!(
        roles(&topology),
        [
            RoleCpus {
                role: CoreRole::PerformanceCores,
                logical_cpus: vec![0, 1, 2, 3],
            },
            RoleCpus {
                role: CoreRole::LowPowerIslandCores,
                logical_cpus: vec![4, 5, 6, 7],
            },
        ]
    );
}

#[test]
fn ryzen_x3d_separates_the_stacked_cache_chiplet_from_the_high_clock_one() {
    let topology = CpuTopology::from(
        [
            cpus(
                0..=3,
                &CoreDesign::NotExposed,
                &cache(3, 96.0, 0..=3),
                5250.0,
            ),
            cpus(
                4..=7,
                &CoreDesign::NotExposed,
                &cache(3, 32.0, 4..=7),
                5750.0,
            ),
        ]
        .concat()
        .as_slice(),
    );
    assert_eq!(
        roles(&topology),
        [
            RoleCpus {
                role: CoreRole::StackedCacheCores,
                logical_cpus: vec![0, 1, 2, 3],
            },
            RoleCpus {
                role: CoreRole::HighClockCores,
                logical_cpus: vec![4, 5, 6, 7],
            },
        ]
    );
}

#[test]
fn ryzen_ai_separates_full_cores_from_compact_ones() {
    let topology = CpuTopology::from(
        [
            cpus(
                0..=3,
                &CoreDesign::NotExposed,
                &cache(3, 16.0, 0..=3),
                5100.0,
            ),
            cpus(
                4..=11,
                &CoreDesign::NotExposed,
                &cache(3, 8.0, 4..=11),
                3300.0,
            ),
        ]
        .concat()
        .as_slice(),
    );
    assert_eq!(
        roles(&topology),
        [
            RoleCpus {
                role: CoreRole::PerformanceCores,
                logical_cpus: vec![0, 1, 2, 3],
            },
            RoleCpus {
                role: CoreRole::CompactCores,
                logical_cpus: (4..=11).collect(),
            },
        ]
    );
}

#[test]
fn three_arm_parts_put_the_middle_one_in_mid_capacity() {
    let l3 = cache(3, 2.0, 0..=2);
    let topology = CpuTopology::from(
        [
            cpus(0..=0, &arm_part("0xd46", 400), &l3, 1800.0),
            cpus(1..=1, &arm_part("0xd47", 800), &l3, 2400.0),
            cpus(2..=2, &arm_part("0xd48", 1024), &l3, 3000.0),
        ]
        .concat()
        .as_slice(),
    );
    assert_eq!(
        roles(&topology),
        [
            RoleCpus {
                role: CoreRole::PerformanceCores,
                logical_cpus: vec![2],
            },
            RoleCpus {
                role: CoreRole::MidCapacityCores,
                logical_cpus: vec![1],
            },
            RoleCpus {
                role: CoreRole::EfficientCores,
                logical_cpus: vec![0],
            },
        ]
    );
}
