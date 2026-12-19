use std::{path::PathBuf, sync::Arc, time::Duration};

use bytesize::ByteSize;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    virtualization_menu::{
        menu_routing::VirtualizationMenuMessage,
        virtualbox_machines_group::VirtualBoxMachinesMessage,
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
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    virtualbox_machines::{
        VirtualBoxFrontend, VirtualBoxMachine, VirtualBoxMachineListing, VirtualBoxSettingsFile,
    },
};
use sottomano_toml_config::screen_edges::Position;

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const HOVERED_MACHINE_PID: i32 = 61_402;

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::VirtualBoxMachines],
        messages: [VirtualBoxMachinesMessage::Detail(Ok(Arc::new(
            FamilyDetails {
                details: vec![VirtualBoxMachine {
                    listing: VirtualBoxMachineListing {
                        pid: ProcessId::try_from(HOVERED_MACHINE_PID).unwrap(),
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
            },
        )))]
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
