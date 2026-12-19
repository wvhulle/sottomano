use std::{path::PathBuf, sync::Arc, time::Duration};

use bytesize::ByteSize;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    virtualization_menu::{
        apptainer_containers_group::ApptainerContainersMessage,
        menu_routing::VirtualizationMenuMessage,
    },
};
use sottomano_ctl::system_ids::ProcessId;
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    apptainer_containers::{
        ApptainerContainer, ApptainerContainerListing, ApptainerImage, ContainedCommand,
        ContainerOwner,
    },
    container_family_snapshots::FamilyDetails,
};
use sottomano_toml_config::screen_edges::Position;

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const HOVERED_RUNTIME_PID: i32 = 70_215;

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::ApptainerContainers],
        messages: [ApptainerContainersMessage::Detail(Ok(Arc::new(
            FamilyDetails {
                details: vec![ApptainerContainer {
                    listing: ApptainerContainerListing {
                        runtime_pid: ProcessId::try_from(HOVERED_RUNTIME_PID).unwrap(),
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
            },
        )))]
        .into_iter()
        .map(|message| {
            PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(
                VirtualizationMenuMessage::ApptainerContainers(message),
            ))
        })
        .collect(),
    }
}

pub fn group(config: &sottomano_toml_config::Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
