use std::time::Duration;

use bytesize::ByteSize;
use sottomano_menus::{
    bottom_end_zone::{
        BottomEndMessage,
        virtualization_menu::{
            flatpak_sandboxes_group::FlatpakSandboxesMessage,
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
    container_family_snapshots::FamilyDetails,
    container_runtime_facts::{ContainerMemoryUse, ContainerStartTime},
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    flatpak_sandboxes::{FlatpakBranch, FlatpakRuntime, FlatpakSandbox, FlatpakSandboxListing},
};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const HOVERED_INSTANCE_ID: &str = "1849302754";

fn flatpak_sandbox(
    instance_id: &str,
    application_id: &str,
    sandbox_pid: u32,
    memory_in_use: ByteSize,
    running_for: Duration,
    clock: Clock,
) -> FlatpakSandbox {
    FlatpakSandbox {
        listing: FlatpakSandboxListing {
            application_id: application_id.to_owned(),
            instance_id: instance_id.to_owned(),
        },
        runtime_reference: FlatpakRuntime::Reference(
            "runtime/org.freedesktop.Platform/x86_64/24.08".to_owned(),
        ),
        branch: FlatpakBranch::Named("stable".to_owned()),
        sandbox_pid,
        started_at: ContainerStartTime::StartedAt(clock.wall - running_for),
        memory_in_use: ContainerMemoryUse::Measured(memory_in_use),
    }
}

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: sottomano_toml_config::screen_edges::Position::Top,
        families: vec![IndicatorGroupFamily::FlatpakSandboxes],
        messages: [FlatpakSandboxesMessage::Detail(
            SnapshotDelivery::fixture_delivered(
                Ok(FamilyDetails {
                    details: vec![
                        flatpak_sandbox(
                            HOVERED_INSTANCE_ID,
                            "com.spotify.Client",
                            72_310,
                            ByteSize::mib(712),
                            Duration::from_hours(3),
                            clock,
                        ),
                        flatpak_sandbox(
                            "2210043981",
                            "org.gnome.Calculator",
                            80_455,
                            ByteSize::mib(96),
                            Duration::from_mins(12),
                            clock,
                        ),
                    ],
                }),
                DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(5))),
            ),
        )]
        .into_iter()
        .map(|message| {
            PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(
                VirtualizationMenuMessage::FlatpakSandboxes(message),
            ))
        })
        .collect(),
    }
}

pub fn group(config: &sottomano_toml_config::Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
