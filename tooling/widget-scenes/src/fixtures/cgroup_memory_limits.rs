use std::time::Duration;

use bytesize::ByteSize;
use sottomano_menus::{
    bottom_end_zone::{
        BottomEndMessage,
        virtualization_menu::{
            cgroup_memory_limits_group::CgroupMemoryLimitsMessage,
            menu_routing::VirtualizationMenuMessage,
        },
    },
    group_menus::group_menu_state::GroupMenuTopic,
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    cgroup_memory_limits::{LimitedCgroup, LimitedCgroups},
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    system_protocol_clients::sysfs_cgroup_memory::{
        CgroupMemorySample, MemoryBound, MemoryEventCounts, MemoryPressure, SwapUsage,
    },
};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const HOVERED_CGROUP_PATH: &str = "/ci.slice/ci-runners.slice";

fn ci_runners_near_their_throttle_mark() -> LimitedCgroup {
    LimitedCgroup {
        unit_name: "ci-runners.slice".to_owned(),
        cgroup_path: HOVERED_CGROUP_PATH.to_owned(),
        memory: CgroupMemorySample {
            current: ByteSize::mib(9_830),
            high: MemoryBound::Bytes(ByteSize::gib(10)),
            max: MemoryBound::Bytes(ByteSize::gib(12)),
            swap_current: SwapUsage::Accounted(ByteSize::mib(1_240)),
            swap_max: MemoryBound::Bytes(ByteSize::gib(4)),
            stalled_percent_last_ten_seconds: MemoryPressure::StalledPercent(4.2),
            event_counts: MemoryEventCounts {
                throttled_at_high: 2,
                reached_max: 0,
                oom_kills: 0,
            },
        },
    }
}

fn nix_daemon_building() -> LimitedCgroup {
    LimitedCgroup {
        unit_name: "nix-daemon.service".to_owned(),
        cgroup_path: "/system.slice/nix-daemon.service".to_owned(),
        memory: CgroupMemorySample {
            current: ByteSize::mib(3_460),
            high: MemoryBound::Bytes(ByteSize::gib(14)),
            max: MemoryBound::Unbounded,
            swap_current: SwapUsage::Accounted(ByteSize::mib(80)),
            swap_max: MemoryBound::Unbounded,
            stalled_percent_last_ten_seconds: MemoryPressure::StalledPercent(0.0),
            event_counts: MemoryEventCounts::default(),
        },
    }
}

fn guest_machines() -> LimitedCgroup {
    LimitedCgroup {
        unit_name: "machine.slice".to_owned(),
        cgroup_path: "/machine.slice".to_owned(),
        memory: CgroupMemorySample {
            current: ByteSize::mib(940),
            high: MemoryBound::Unbounded,
            max: MemoryBound::Unbounded,
            swap_current: SwapUsage::Accounted(ByteSize::mib(310)),
            swap_max: MemoryBound::Unbounded,
            stalled_percent_last_ten_seconds: MemoryPressure::StalledPercent(0.0),
            event_counts: MemoryEventCounts::default(),
        },
    }
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: sottomano_toml_config::screen_edges::Position::Top,
        families: vec![IndicatorGroupFamily::CgroupMemoryLimits],
        messages: [CgroupMemoryLimitsMessage::Cgroups(
            SnapshotDelivery::fixture_delivered(
                Ok(LimitedCgroups {
                    cgroups: vec![
                        ci_runners_near_their_throttle_mark(),
                        nix_daemon_building(),
                        guest_machines(),
                    ],
                }),
                DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(5))),
            ),
        )]
        .into_iter()
        .map(|message| {
            PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(
                VirtualizationMenuMessage::CgroupMemoryLimits(message),
            ))
        })
        .collect(),
    }
}

pub fn group(config: &sottomano_toml_config::Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
