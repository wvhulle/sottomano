use std::time::Duration;

use bytesize::ByteSize;
use sottomano_panel_menus::{
    panel_bars::top_bar::TopBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::group_indicators::node_tree::{ChildEvent, KeyedChildEvent};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::memory_indicators::MemoryIndicatorKey,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::TopStartMenuKey},
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::{
    self,
    cpu_memory_compute::{
        memory_growth_trend::{
            ChangingMemoryProcess, ExhaustionProjection, MemoryGrowth, MemoryUsageTrend,
        },
        memory_module_temperatures::{MemoryModuleTemperature, MemoryModuleTemperatures},
        memory_stall_pressure::{MemoryStallPressure, StallAverages},
        memory_usage::{Memory, MemoryProcess, MemoryProcesses},
        swap_paging_activity::{Swap, SwapActivity, SwappedProcess, SwappedProcesses},
    },
};
use sottomano_toml_config::{
    panel_menus::hardware_menu::ram_growth::RamGrowthConfig, screen_edges::Position,
};
use sottomano_top_start_zone::{
    TopStartMessage,
    hardware_menu::{
        memory_board_group::{MemoryBoardMessage, MemoryIndicatorMessage},
        menu_routing::HardwareMenuMessage,
    },
};
use uom::si::{
    f64::{InformationRate, Ratio, ThermodynamicTemperature},
    information_rate::mebibyte_per_second,
    ratio::percent,
    thermodynamic_temperature::degree_celsius,
};

use crate::{
    fixtures::{cycled, host_hardware, sample},
    showcase_message::ShowcaseMessage,
    showcased_group::MenuSeed,
};

const MEMORY_USED_MEBIBYTES: &[u64] = &[21_500, 21_900, 22_300, 21_800];
const STALLED_LAST_MINUTE_PERCENT: &[f64] = &[0.4, 1.2, 6.5, 2.1];
const PAGED_IN_KIBIBYTES_PER_SECOND: &[u64] = &[0, 0, 18_400, 2_300];
const GROWING_TICK: u32 = 2;
const RUNAWAY_FROM_TICK: u32 = 2;

fn hardware_message(message: MemoryBoardMessage) -> PanelMenusMessage {
    PanelMenusMessage::Top(TopBarMessage::Start(TopStartMessage::Hardware(
        HardwareMenuMessage::MemoryBoard(message),
    )))
}

fn indicator_message(
    key: MemoryIndicatorKey,
    message: MemoryIndicatorMessage,
) -> MemoryBoardMessage {
    MemoryBoardMessage::Indicator(KeyedChildEvent {
        key,
        event: ChildEvent::Node(message),
    })
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(TopStartMenuKey::Hardware),
        position: Position::Top,
        families: vec![IndicatorGroupFamily::MemoryBoard],
        messages: memory_indicators(0, memory_growth(0))
            .into_iter()
            .map(hardware_message)
            .chain([PanelMenusMessage::Top(TopBarMessage::Start(
                TopStartMessage::Hardware(HardwareMenuMessage::HostHardware(Box::new(Ok(
                    host_hardware::ryzen_workstation(),
                )))),
            ))])
            .collect(),
    }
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

fn memory_indicators(tick: u32, growth: MemoryGrowth) -> Vec<MemoryBoardMessage> {
    vec![
        indicator_message(
            MemoryIndicatorKey::MemoryUsage,
            MemoryIndicatorMessage::Memory(Ok(Memory {
                used: ByteSize::mib(cycled(MEMORY_USED_MEBIBYTES, tick)),
                total: ByteSize::gib(64),
            })),
        ),
        indicator_message(
            MemoryIndicatorKey::MemoryGrowth,
            MemoryIndicatorMessage::Growth(Ok(growth)),
        ),
        indicator_message(
            MemoryIndicatorKey::StallPressure,
            MemoryIndicatorMessage::StallPressure(Ok(stall_pressure(tick))),
        ),
        indicator_message(
            MemoryIndicatorKey::SwapPaging,
            MemoryIndicatorMessage::SwapActivity(Ok(SwapActivity {
                swap: Swap::Configured {
                    used: ByteSize::mib(512),
                    total: ByteSize::gib(8),
                },
                paged_in_per_second: ByteSize::kib(cycled(PAGED_IN_KIBIBYTES_PER_SECOND, tick)),
                paged_out_per_second: ByteSize::b(0),
            })),
        ),
        MemoryBoardMessage::ModuleTemperatures(Ok(module_temperatures(tick))),
    ]
}

fn mebibytes_per_minute(mebibytes: f64) -> InformationRate {
    InformationRate::new::<mebibyte_per_second>(mebibytes / 60.0)
}

fn steady_memory_growth() -> MemoryGrowth {
    MemoryGrowth {
        trend: MemoryUsageTrend::Measured {
            used_rate: mebibytes_per_minute(-12.0),
            exhaustion: ExhaustionProjection::BeyondProjection,
        },
        filling_limits: RamGrowthConfig::default().full_within.converted(),
        changing_processes: vec![
            changing_process(
                ProcessId::known(2003),
                "thunderbird",
                ByteSize::mib(620),
                -9.0,
            ),
            changing_process(ProcessId::known(2001), "firefox", ByteSize::mib(1_840), 6.5),
            changing_process(
                ProcessId::known(2002),
                "rust-analyzer",
                ByteSize::mib(3_150),
                2.0,
            ),
        ],
    }
}

fn memory_growth(tick: u32) -> MemoryGrowth {
    if tick % 4 != GROWING_TICK {
        return steady_memory_growth();
    }
    rising_memory_growth(1_700.0, Duration::from_secs(150))
}

fn runaway_memory_growth(tick: u32) -> MemoryGrowth {
    if tick < RUNAWAY_FROM_TICK {
        return steady_memory_growth();
    }
    rising_memory_growth(9_800.0, Duration::from_secs(45))
}

fn rising_memory_growth(used_mebibytes_per_minute: f64, full_within: Duration) -> MemoryGrowth {
    MemoryGrowth {
        trend: MemoryUsageTrend::Measured {
            used_rate: mebibytes_per_minute(used_mebibytes_per_minute),
            exhaustion: ExhaustionProjection::FullWithin(full_within),
        },
        filling_limits: RamGrowthConfig::default().full_within.converted(),
        changing_processes: vec![
            changing_process(
                ProcessId::known(2000),
                "cargo",
                ByteSize::mib(3_300),
                1_100.0,
            ),
            changing_process(
                ProcessId::known(2001),
                "firefox",
                ByteSize::mib(1_840),
                420.0,
            ),
            changing_process(
                ProcessId::known(2002),
                "rust-analyzer",
                ByteSize::mib(3_150),
                180.0,
            ),
        ],
    }
}

fn changing_process(
    pid: ProcessId,
    name: &str,
    resident: ByteSize,
    change_mebibytes_per_minute: f64,
) -> ChangingMemoryProcess {
    ChangingMemoryProcess {
        pid,
        name: name.to_owned(),
        resident,
        change_rate: mebibytes_per_minute(change_mebibytes_per_minute),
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
        indicator_message(
            MemoryIndicatorKey::MemoryUsage,
            MemoryIndicatorMessage::MemoryProcesses(Ok(MemoryProcesses {
                processes: [
                    ("firefox", 5_800 + u64::from(tick % 4) * 120),
                    ("rust-analyzer", 3_100 + u64::from(tick % 3) * 90),
                    ("sottomano", 180),
                ]
                .into_iter()
                .zip([1000, 1001, 1002].map(ProcessId::known))
                .map(|((name, mebibytes), pid)| MemoryProcess {
                    pid,
                    name: name.to_owned(),
                    resident: ByteSize::mib(mebibytes),
                })
                .collect(),
            })),
        ),
        indicator_message(
            MemoryIndicatorKey::SwapPaging,
            MemoryIndicatorMessage::SwappedProcesses(Ok(SwappedProcesses {
                processes: [
                    ("firefox", 1_400 + u64::from(tick % 4) * 60),
                    ("rust-analyzer", 620 + u64::from(tick % 3) * 40),
                    ("Xwayland", 85),
                ]
                .into_iter()
                .zip([3000, 3001, 3002].map(ProcessId::known))
                .map(|((name, mebibytes), pid)| SwappedProcess {
                    pid,
                    name: name.to_owned(),
                    swapped: ByteSize::mib(mebibytes),
                })
                .collect(),
            })),
        ),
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
