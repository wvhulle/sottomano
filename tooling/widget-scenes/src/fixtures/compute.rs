use std::time::Duration;

use sottomano_panel_menus::{
    panel_bars::top_bar::TopBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{ChildEvent, KeyedChildEvent},
    toggle_control::ToggleMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::compute_indicators::ComputeIndicatorKey,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::TopStartMenuKey},
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::{
    self,
    cpu_memory_compute::{
        amd_l3_pmu_cache_traffic::{L3CacheTraffic, SharedCacheTraffic},
        amd_x3d_cache_preference::X3dCachePreference,
        cpu_busy_processes::{CpuBusyProcess, CpuBusyProcesses},
        cpu_clock_frequency::{CoreFreq, CpuClock, FrequencyBand, PreferredCoreRank},
        cpu_core_deep_idle::CoreDeepIdle,
        cpu_core_loads::{CoreLoad, CpuCoreLoads, CpuUsage, LoadSplit},
        cpu_power_draw::{CpuPower, PowerZone},
        cpu_temperature::{
            CoreTemperature, CpuCoreTemperatures, CriticalOnset, Temperature, TemperatureSample,
            ThrottleLimit,
        },
        intel_thermal_throttle_counters::{
            CoreThrottledTime, ThermalThrottleActivity, ThrottledTime,
        },
    },
};
use sottomano_toml_config::{
    Config, panel_menus::hardware_menu::temperature_sensors::ThresholdOverrides,
    screen_edges::Position,
};
use sottomano_top_start_zone::{
    TopStartMessage,
    hardware_menu::{
        compute_group::{ComputeIndicatorMessage, ComputeMessage},
        menu_routing::HardwareMenuMessage,
    },
};
use uom::si::{
    f64::{Frequency, Power, Ratio, ThermodynamicTemperature},
    frequency::megahertz,
    power::watt,
    ratio::percent,
    thermodynamic_temperature::degree_celsius,
};

use crate::{
    fixtures::{
        cycled,
        host_hardware::{
            self, CORES_PER_CHIPLET, HIGH_CLOCK_CHIPLET, PHYSICAL_CORE_COUNT,
            dual_chiplet_topology, logical_cpus, owning_chiplet,
        },
        sample,
    },
    showcase_message::ShowcaseMessage,
    showcased_group::{MenuSeed, ShowcasedGroup},
};

const CPU_BUSY_PERCENT: &[f64] = &[37.0, 52.0, 44.0, 61.0, 48.0];
const TEMPERATURE_CELSIUS: &[f64] = &[58.0, 61.0, 63.0, 60.0];
const PACKAGE_WATTS: &[f64] = &[48.0, 63.0, 55.0, 71.0];
const CHIPLET_PEAK_MEGAHERTZ: [f64; 2] = [5250.0, 5650.0];
const CLOCK_FLOOR_MEGAHERTZ: f64 = 545.0;
const CHIPLET_PREFERENCE_RANKS: [u32; 2] = [236, 171];
const CHIPLET_LOOKUPS_PER_SECOND: [f64; 2] = [182.0e6, 94.0e6];
const CHIPLET_HIT_PERCENT: [f64; 2] = [71.0, 46.0];
const TEMPERATURE_LIMIT_CELSIUS: f64 = 95.0;

fn hardware_message(message: ComputeMessage) -> PanelMenusMessage {
    PanelMenusMessage::Top(TopBarMessage::Start(TopStartMessage::Hardware(
        HardwareMenuMessage::Compute(message),
    )))
}

fn indicator_message(key: ComputeIndicatorKey, message: ComputeIndicatorMessage) -> ComputeMessage {
    ComputeMessage::Indicator(KeyedChildEvent {
        key,
        event: ChildEvent::Node(message),
    })
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    let hardware_identity =
        PanelMenusMessage::Top(TopBarMessage::Start(TopStartMessage::Hardware(
            HardwareMenuMessage::HostHardware(Box::new(Ok(host_hardware::ryzen_workstation()))),
        )));
    let cache_preference = indicator_message(
        ComputeIndicatorKey::X3dCacheMode,
        ComputeIndicatorMessage::CachePreference(ToggleMessage::Sample(Ok(
            X3dCachePreference::Cache,
        ))),
    );
    MenuSeed {
        topic: MenuPath::from(TopStartMenuKey::Hardware),
        position: Position::Top,
        families: vec![IndicatorGroupFamily::Compute],
        messages: latest_snapshot_messages(0)
            .into_iter()
            .chain([cache_preference])
            .map(hardware_message)
            .chain([hardware_identity])
            .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

pub fn live(clock: Clock) -> Vec<ShowcaseMessage> {
    let tick = sample(clock);
    latest_snapshot_messages(tick)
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

fn celsius(degrees: f64) -> ThermodynamicTemperature {
    ThermodynamicTemperature::new::<degree_celsius>(degrees)
}

fn latest_snapshot_messages(tick: u32) -> [ComputeMessage; 4] {
    let package = cycled(PACKAGE_WATTS, tick);
    [
        ComputeMessage::CpuClock(Ok(cpu_clock(tick))),
        indicator_message(
            ComputeIndicatorKey::CpuLoad,
            ComputeIndicatorMessage::Usage(Ok(CpuUsage {
                busy: Ratio::new::<percent>(cycled(CPU_BUSY_PERCENT, tick)),
            })),
        ),
        ComputeMessage::CpuTemperature(Ok(Temperature {
            samples: ["Tctl", "Tccd1", "Tccd2"]
                .into_iter()
                .zip([0.0, -6.0, -3.0])
                .map(|(label, offset)| TemperatureSample {
                    chip: "k10temp".to_owned(),
                    label: label.to_owned(),
                    temperature: celsius(cycled(TEMPERATURE_CELSIUS, tick) + offset),
                    limit: ThrottleLimit::ThrottlesAt(celsius(TEMPERATURE_LIMIT_CELSIUS)),
                })
                .collect(),
            throttle_limit: ThrottleLimit::ThrottlesAt(celsius(TEMPERATURE_LIMIT_CELSIUS)),
            overrides: ThresholdOverrides::default(),
            critical_since: CriticalOnset::BelowCritical,
        })),
        indicator_message(
            ComputeIndicatorKey::CpuPowerDraw,
            ComputeIndicatorMessage::Power(Ok(CpuPower {
                zones: vec![
                    PowerZone {
                        name: "package".to_owned(),
                        draw: Power::new::<watt>(package),
                    },
                    PowerZone {
                        name: "core".to_owned(),
                        draw: Power::new::<watt>(package * 0.65),
                    },
                ],
            })),
        ),
    ]
}

const FIXTURE_LOGICAL_CPUS: f64 = 16.0;

fn hover_fetched_snapshot_messages(tick: u32) -> Vec<ComputeMessage> {
    let busy = cycled(CPU_BUSY_PERCENT, tick);
    vec![
        indicator_message(
            ComputeIndicatorKey::CpuProcessLoad,
            ComputeIndicatorMessage::BusyProcesses(Ok(CpuBusyProcesses {
                processes: [("cargo", 0.5), ("rust-analyzer", 0.3), ("firefox", 0.15)]
                    .into_iter()
                    .zip([1000, 1001, 1002].map(ProcessId::known))
                    .map(|((name, share), pid)| CpuBusyProcess {
                        pid,
                        name: name.to_owned(),
                        busy_threads: Ratio::new::<percent>(busy * share * FIXTURE_LOGICAL_CPUS),
                        machine_share: Ratio::new::<percent>(busy * share),
                    })
                    .collect(),
            })),
        ),
        core_loads_fetched(tick),
        ComputeMessage::CacheTraffic(Ok(cache_traffic(tick))),
        indicator_message(
            ComputeIndicatorKey::CpuTemperature,
            ComputeIndicatorMessage::CoreTemperatures(Ok(core_temperatures(tick))),
        ),
    ]
}

fn physical_core_index(logical_cpu: u32) -> u32 {
    logical_cpu % PHYSICAL_CORE_COUNT
}

fn thread_busy_percent(logical_cpu: u32, tick: u32) -> f64 {
    let sibling_offset = if logical_cpu >= PHYSICAL_CORE_COUNT {
        9
    } else {
        0
    };
    let wave = (physical_core_index(logical_cpu) * 17 + tick * 11 + sibling_offset) % 70;
    let chiplet_bias = if owning_chiplet(logical_cpu) == HIGH_CLOCK_CHIPLET {
        -12.0
    } else {
        8.0
    };
    (f64::from(wave) + chiplet_bias).clamp(2.0, 96.0)
}

fn core_loads_fetched(tick: u32) -> ComputeMessage {
    ComputeMessage::CoreLoads(Ok(core_loads(tick)))
}

fn core_loads(tick: u32) -> CpuCoreLoads {
    CpuCoreLoads {
        cores: logical_cpus()
            .map(|logical_cpu| {
                let busy = thread_busy_percent(logical_cpu, tick);
                CoreLoad {
                    core: logical_cpu,
                    busy: Ratio::new::<percent>(busy),
                    split: LoadSplit {
                        user: Ratio::new::<percent>(busy * 0.78),
                        system: Ratio::new::<percent>(busy * 0.17),
                        iowait: Ratio::new::<percent>(busy * 0.03),
                        irq: Ratio::new::<percent>(busy * 0.02),
                    },
                }
            })
            .collect(),
        deep_idle: logical_cpus()
            .map(|logical_cpu| CoreDeepIdle {
                core: logical_cpu,
                share: Ratio::new::<percent>(100.0 - thread_busy_percent(logical_cpu, tick) - 4.0),
            })
            .collect(),
        topology: dual_chiplet_topology(),
    }
}

fn cpu_clock(tick: u32) -> CpuClock {
    CpuClock {
        cores: logical_cpus()
            .map(|logical_cpu| {
                let chiplet = owning_chiplet(logical_cpu);
                let peak = CHIPLET_PEAK_MEGAHERTZ[chiplet];
                let busy_share =
                    thread_busy_percent(physical_core_index(logical_cpu), tick) / 100.0;
                let position_in_chiplet = physical_core_index(logical_cpu) % CORES_PER_CHIPLET;
                CoreFreq {
                    core: logical_cpu,
                    frequency: Frequency::new::<megahertz>(
                        (peak * (0.62 + 0.36 * busy_share)).round(),
                    ),
                    band: FrequencyBand {
                        floor: Frequency::new::<megahertz>(CLOCK_FLOOR_MEGAHERTZ),
                        policy_ceiling: Frequency::new::<megahertz>(peak),
                        hardware_ceiling: Frequency::new::<megahertz>(peak),
                    },
                    preference_rank: PreferredCoreRank::Ranked(
                        CHIPLET_PREFERENCE_RANKS[chiplet] - position_in_chiplet,
                    ),
                }
            })
            .collect(),
        limit_causes: Vec::new(),
        thermal_throttle_activity: ThermalThrottleActivity::Throttling {
            package: ThrottledTime {
                throttled: Duration::from_millis(5400),
                share_of_window: Ratio::new::<percent>(18.0),
            },
            throttled_cores: [2, 3]
                .map(|cpu| CoreThrottledTime {
                    cpu,
                    throttled_time: ThrottledTime {
                        throttled: Duration::from_millis(1200),
                        share_of_window: Ratio::new::<percent>(4.0),
                    },
                })
                .into(),
        },
        topology: dual_chiplet_topology(),
    }
}

fn core_temperatures(tick: u32) -> CpuCoreTemperatures {
    let package = cycled(TEMPERATURE_CELSIUS, tick);
    CpuCoreTemperatures {
        cores: logical_cpus()
            .map(|logical_cpu| {
                let physical_core = physical_core_index(logical_cpu);
                let chiplet_offset = if owning_chiplet(logical_cpu) == HIGH_CLOCK_CHIPLET {
                    -2.0
                } else {
                    -7.0
                };
                let core_offset = f64::from((physical_core * 5 + tick) % 6);
                CoreTemperature {
                    core: logical_cpu,
                    temperature: celsius(package + chiplet_offset + core_offset),
                    limit: ThrottleLimit::ThrottlesAt(celsius(TEMPERATURE_LIMIT_CELSIUS)),
                    overrides: ThresholdOverrides::default(),
                }
            })
            .collect(),
        topology: dual_chiplet_topology(),
    }
}

fn cache_traffic(tick: u32) -> L3CacheTraffic {
    let swing = f64::from(tick % 4) * 0.06;
    L3CacheTraffic {
        caches: [0, CORES_PER_CHIPLET]
            .into_iter()
            .zip(
                CHIPLET_LOOKUPS_PER_SECOND
                    .into_iter()
                    .zip(CHIPLET_HIT_PERCENT),
            )
            .map(
                |(counted_on_cpu, (lookups_per_second, hit_percent))| SharedCacheTraffic {
                    counted_on_cpu,
                    lookups_per_second: lookups_per_second * (1.0 + swing),
                    hit_rate: Ratio::new::<percent>(hit_percent - swing * 20.0),
                },
            )
            .collect(),
    }
}
