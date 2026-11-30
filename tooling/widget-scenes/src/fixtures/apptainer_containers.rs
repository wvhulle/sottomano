use std::{path::PathBuf, time::Duration};

use bytesize::ByteSize;
use sottomano_menus::panel_menus::virtualization_menu::apptainer_containers_group::{
    ApptainerContainersGroup, ApptainerContainersMessage,
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::{
    SnapshotDelivery,
    apptainer_containers::{
        ApptainerContainer, ApptainerContainerListing, ApptainerImage, ContainedCommand,
        ContainerOwner,
    },
    container_family_snapshots::FamilyDetails,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
};

use crate::showcased_group::ShowcasedGroup;

pub const HOVERED_RUNTIME_PID: i32 = 70_215;

pub fn group(clock: Clock) -> ShowcasedGroup {
    let mut group = ApptainerContainersGroup::default();
    let _ = group.update(
        ApptainerContainersMessage::Detail(SnapshotDelivery::fixture_delivered(
            Ok(FamilyDetails {
                details: vec![ApptainerContainer {
                    listing: ApptainerContainerListing {
                        runtime_pid: HOVERED_RUNTIME_PID,
                        container_name: "pytorch_24.08".to_owned(),
                    },
                    runtime_title: "Apptainer runtime parent".to_owned(),
                    image_file: ApptainerImage::LoopMounted(PathBuf::from(
                        "/home/user/images/pytorch_24.08.sif",
                    )),
                    running_command: ContainedCommand::Running(
                        "python3 train.py --epochs 40".to_owned(),
                    ),
                    owner: ContainerOwner::Account("user".to_owned()),
                    started_at: clock.wall - Duration::from_mins(73),
                    memory_in_use: ByteSize::mib(5_870),
                }],
            }),
            DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(5))),
        )),
        clock,
    );
    ShowcasedGroup::ApptainerContainers(Box::new(group))
}
