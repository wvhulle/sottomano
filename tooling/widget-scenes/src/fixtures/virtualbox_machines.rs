use std::{path::PathBuf, time::Duration};

use bytesize::ByteSize;
use sottomano_menus::{
    bottom_end_zone::{
        BottomEndMessage,
        virtualization_menu::{
            menu_routing::VirtualizationMenuMessage,
            virtualbox_machines_group::VirtualBoxMachinesMessage,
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
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    virtualbox_machines::{
        VirtualBoxFrontend, VirtualBoxMachine, VirtualBoxMachineListing, VirtualBoxSettingsFile,
    },
};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const HOVERED_MACHINE_PID: i32 = 61_402;

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: sottomano_toml_config::screen_edges::Position::Top,
        families: vec![IndicatorGroupFamily::VirtualBoxMachines],
        messages: [VirtualBoxMachinesMessage::Detail(
            SnapshotDelivery::fixture_delivered(
                Ok(FamilyDetails {
                    details: vec![VirtualBoxMachine {
                        listing: VirtualBoxMachineListing {
                            pid: HOVERED_MACHINE_PID,
                            machine_name: "windows11".to_owned(),
                            machine_reference: "6c1f1d2e-4b7a-4e8f-9a3b-0d5c2e7f8a91".to_owned(),
                        },
                        frontend: VirtualBoxFrontend::Headless,
                        guest_memory: GuestMemorySize::Configured(ByteSize::gib(8)),
                        guest_cores: GuestCoreCount::Configured(4),
                        settings_file: VirtualBoxSettingsFile::Found(PathBuf::from(
                            "/home/user/VirtualBox VMs/windows11/windows11.vbox",
                        )),
                        started_at: clock.wall - Duration::from_mins(48),
                        memory_in_use: ByteSize::mib(8_420),
                    }],
                }),
                DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(5))),
            ),
        )]
        .into_iter()
        .map(|message| {
            PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(
                VirtualizationMenuMessage::VirtualBoxMachines(message),
            ))
        })
        .collect(),
    }
}

pub fn group(config: &sottomano_toml_config::Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
