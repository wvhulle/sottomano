use std::{sync::Arc, time::Duration};

use bytesize::ByteSize;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    virtualization_menu::{
        flatpak_sandboxes_group::FlatpakSandboxesMessage, menu_routing::VirtualizationMenuMessage,
    },
};
use sottomano_ctl::system_ids::ProcessId;
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    container_family_snapshots::FamilyDetails,
    container_runtime_facts::{ContainerMemoryUse, ContainerStartTime},
    flatpak_sandboxes::{FlatpakBranch, FlatpakRuntime, FlatpakSandbox, FlatpakSandboxListing},
};
use sottomano_toml_config::screen_edges::Position;

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const HOVERED_INSTANCE_ID: &str = "1849302754";

fn flatpak_sandbox(
    instance_id: &str,
    application_id: &str,
    sandbox_pid: ProcessId,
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
        position: Position::Top,
        families: vec![IndicatorGroupFamily::FlatpakSandboxes],
        messages: [FlatpakSandboxesMessage::Detail(Ok(Arc::new(
            FamilyDetails {
                details: vec![
                    flatpak_sandbox(
                        HOVERED_INSTANCE_ID,
                        "com.spotify.Client",
                        ProcessId::try_from(72_310).unwrap(),
                        ByteSize::mib(712),
                        Duration::from_hours(3),
                        clock,
                    ),
                    flatpak_sandbox(
                        "2210043981",
                        "org.gnome.Calculator",
                        ProcessId::try_from(80_455).unwrap(),
                        ByteSize::mib(96),
                        Duration::from_mins(12),
                        clock,
                    ),
                ],
            },
        )))]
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
