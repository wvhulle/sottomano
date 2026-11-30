use std::{path::PathBuf, time::Duration};

use bytesize::ByteSize;
use sottomano_menus::panel_menus::virtualization_menu::virtualbox_machines_group::{
    VirtualBoxMachinesGroup, VirtualBoxMachinesMessage,
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::{
    SnapshotDelivery,
    container_family_snapshots::FamilyDetails,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    virtualbox_machines::{
        VirtualBoxFrontend, VirtualBoxMachine, VirtualBoxMachineListing, VirtualBoxSettingsFile,
    },
};

use crate::showcased_group::ShowcasedGroup;

pub const HOVERED_MACHINE_PID: i32 = 61_402;

pub fn group(clock: Clock) -> ShowcasedGroup {
    let mut group = VirtualBoxMachinesGroup::default();
    let _ = group.update(
        VirtualBoxMachinesMessage::Detail(SnapshotDelivery::fixture_delivered(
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
        )),
        clock,
    );
    ShowcasedGroup::VirtualBoxMachines(Box::new(group))
}
