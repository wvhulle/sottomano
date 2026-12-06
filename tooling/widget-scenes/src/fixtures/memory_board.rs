use std::time::Duration;

use bytesize::ByteSize;
use sottomano_menus::{
    group_menus::group_menu_state::GroupMenuTopic,
    panel_menus::menu_routing::PanelMenusMessage,
    top_start_zone::{
        TopStartMessage,
        hardware_menu::{
            memory_board_group::{
                MemoryBoardMessage, memory_growth::MemoryGrowthMessage,
                memory_usage::MemoryUsageMessage, stall_pressure::StallPressureMessage,
                swap_activity::SwapPagingMessage,
            },
            menu_routing::HardwareMenuMessage,
        },
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    cpu_memory_compute::{
        memory_growth_trend::{
            ExhaustionProjection, GrowingMemoryProcess, MemoryGrowth, MemoryUsageTrend,
        },
        memory_module_temperatures::{MemoryModuleTemperature, MemoryModuleTemperatures},
        memory_stall_pressure::{MemoryStallPressure, StallAverages},
        memory_usage::{Memory, MemoryProcess, MemoryProcesses},
        swap_paging_activity::{Swap, SwapActivity, SwappedProcess, SwappedProcesses},
    },
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
};
use sottomano_toml_config::{
    Config, panel_menus::hardware_menu::memory_growth_trend::MemoryGrowthTrendConfig,
    screen_edges::Position, severity::SeverityLimits,
};
use uom::si::{
    f64::{Ratio, ThermodynamicTemperature},
    ratio::percent,
    thermodynamic_temperature::degree_celsius,
};

use crate::{
    fixtures::{cycled, host_hardware, sample},
    showcase_message::ShowcaseMessage,
    showcased_group::{MenuSeed, ShowcasedGroup},
};

const MEMORY_USED_MEBIBYTES: &[u64] = &[21_500, 21_900, 22_300, 21_800];
const STALLED_LAST_MINUTE_PERCENT: &[f64] = &[0.4, 1.2, 6.5, 2.1];
const PAGED_IN_KIBIBYTES_PER_SECOND: &[u64] = &[0, 0, 18_400, 2_300];
const GROWING_TICK: u32 = 2;
const RUNAWAY_FROM_TICK: u32 = 2;

fn hardware_message(message: MemoryBoardMessage) -> PanelMenusMessage {
    PanelMenusMessage::TopStart(TopStartMessage::Hardware(HardwareMenuMessage::MemoryBoard(
        message,
    )))
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Hardware,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::MemoryBoard],
        messages: memory_indicators(0, memory_growth(0))
            .into_iter()
            .chain([MemoryBoardMessage::Hardware(
                host_hardware::ryzen_workstation_delivery(),
            )])
            .map(hardware_message)
            .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

pub fn live(clock: Clock) -> Vec<ShowcaseMessage> {
    let tick = sample(clock);
    live_with_growth(tick, memory_growth(tick))
}

pub fn runaway_growth_live(clock: Clock) -> Vec<ShowcaseMessage> {
    let tick = sample(clock);
    live_with_growth(tick, runaway_memory_growth(tick))
}

fn live_with_growth(tick: u32, growth: MemoryGrowth) -> Vec<ShowcaseMessage> {
    memory_indicators(tick, growth)
        .into_iter()
        .chain(hover_fetched_snapshot_messages(tick))
        .map(|message| ShowcaseMessage::PanelMenus(hardware_message(message)))
        .collect()
}

pub fn on_hover() -> Vec<PanelMenusMessage> {
    hover_fetched_snapshot_messages(0)
        .into_iter()
        .map(hardware_message)
        .collect()
}

fn polled_every(seconds: u64) -> DeliveryCadence {
    DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(seconds)))
}

fn memory_indicators(tick: u32, growth: MemoryGrowth) -> Vec<MemoryBoardMessage> {
    vec![
        MemoryBoardMessage::MemoryUsage(MemoryUsageMessage::Memory(
            SnapshotDelivery::fixture_delivered(
                Ok(Memory {
                    used: ByteSize::mib(cycled(MEMORY_USED_MEBIBYTES, tick)),
                    total: ByteSize::gib(64),
                }),
                polled_every(5),
            ),
        )),
        MemoryBoardMessage::MemoryGrowth(MemoryGrowthMessage::Growth(
            SnapshotDelivery::fixture_delivered(Ok(growth), polled_every(2)),
        )),
        MemoryBoardMessage::StallPressure(StallPressureMessage::Pressure(
            SnapshotDelivery::fixture_delivered(Ok(stall_pressure(tick)), polled_every(2)),
        )),
        MemoryBoardMessage::SwapPaging(SwapPagingMessage::Activity(
            SnapshotDelivery::fixture_delivered(
                Ok(SwapActivity {
                    swap: Swap::Configured {
                        used: ByteSize::mib(512),
                        total: ByteSize::gib(8),
                    },
                    paged_in_per_second: ByteSize::kib(cycled(PAGED_IN_KIBIBYTES_PER_SECOND, tick)),
                    paged_out_per_second: ByteSize::b(0),
                }),
                polled_every(2),
            ),
        )),
        MemoryBoardMessage::ModuleTemperatures(SnapshotDelivery::fixture_delivered(
            Ok(module_temperatures(tick)),
            polled_every(5),
        )),
    ]
}

fn steady_memory_growth() -> MemoryGrowth {
    MemoryGrowth {
        trend: MemoryUsageTrend::Steady,
        filling_limits: SeverityLimits::from(&MemoryGrowthTrendConfig::default()),
        growing_processes: Vec::new(),
    }
}

fn memory_growth(tick: u32) -> MemoryGrowth {
    if tick % 4 != GROWING_TICK {
        return steady_memory_growth();
    }
    rising_memory_growth(ByteSize::mib(1_700), Duration::from_secs(150))
}

fn runaway_memory_growth(tick: u32) -> MemoryGrowth {
    if tick < RUNAWAY_FROM_TICK {
        return steady_memory_growth();
    }
    rising_memory_growth(ByteSize::mib(9_800), Duration::from_secs(45))
}

fn rising_memory_growth(used_per_minute: ByteSize, full_within: Duration) -> MemoryGrowth {
    MemoryGrowth {
        trend: MemoryUsageTrend::Rising {
            used_per_minute,
            exhaustion: ExhaustionProjection::FullWithin(full_within),
        },
        filling_limits: SeverityLimits::from(&MemoryGrowthTrendConfig::default()),
        growing_processes: vec![
            growing_process(2000, "cargo", ByteSize::mib(1_100)),
            growing_process(2001, "firefox", ByteSize::mib(420)),
            growing_process(2002, "rust-analyzer", ByteSize::mib(180)),
        ],
    }
}

fn growing_process(pid: i32, name: &str, growth_per_minute: ByteSize) -> GrowingMemoryProcess {
    GrowingMemoryProcess {
        pid,
        name: name.to_owned(),
        resident: ByteSize::b(growth_per_minute.as_u64() * 3),
        growth_per_minute,
    }
}

fn stall_pressure(tick: u32) -> MemoryStallPressure {
    let stalled_share =
        |scale: f64| Ratio::new::<percent>(cycled(STALLED_LAST_MINUTE_PERCENT, tick) * scale);
    let averages = |scale: f64| StallAverages {
        last_10_seconds: stalled_share(scale * 1.6),
        last_minute: stalled_share(scale),
        last_5_minutes: stalled_share(scale * 0.7),
    };
    MemoryStallPressure {
        some: averages(1.0),
        full: averages(0.8),
    }
}

fn hover_fetched_snapshot_messages(tick: u32) -> Vec<MemoryBoardMessage> {
    vec![
        MemoryBoardMessage::MemoryUsage(MemoryUsageMessage::MemoryProcesses(
            SnapshotDelivery::fixture_delivered(
                Ok(MemoryProcesses {
                    processes: [
                        ("firefox", 5_800 + u64::from(tick % 4) * 120),
                        ("rust-analyzer", 3_100 + u64::from(tick % 3) * 90),
                        ("sottomano", 180),
                    ]
                    .into_iter()
                    .zip(1000..)
                    .map(|((name, mebibytes), pid)| MemoryProcess {
                        pid,
                        name: name.to_owned(),
                        resident: ByteSize::mib(mebibytes),
                    })
                    .collect(),
                }),
                DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(3))),
            ),
        )),
        MemoryBoardMessage::SwapPaging(SwapPagingMessage::SwappedProcesses(
            SnapshotDelivery::fixture_delivered(
                Ok(SwappedProcesses {
                    processes: [
                        ("firefox", 1_400 + u64::from(tick % 4) * 60),
                        ("rust-analyzer", 620 + u64::from(tick % 3) * 40),
                        ("Xwayland", 85),
                    ]
                    .into_iter()
                    .zip(3000..)
                    .map(|((name, mebibytes), pid)| SwappedProcess {
                        pid,
                        name: name.to_owned(),
                        swapped: ByteSize::mib(mebibytes),
                    })
                    .collect(),
                }),
                DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(3))),
            ),
        )),
    ]
}

fn module_temperatures(tick: u32) -> MemoryModuleTemperatures {
    MemoryModuleTemperatures {
        modules: [("0-0051", 41.5), ("0-0053", 43.0)]
            .into_iter()
            .map(|(bus_address, degrees)| MemoryModuleTemperature {
                bus_address: bus_address.to_owned(),
                temperature: ThermodynamicTemperature::new::<degree_celsius>(
                    degrees + f64::from(tick % 3) * 0.25,
                ),
            })
            .collect(),
    }
}
