use std::{path::PathBuf, time::Duration};

use bytesize::ByteSize;
use sottomano_menus::{
    bottom_end_zone::{
        BottomEndMessage,
        virtualization_menu::{
            lxc_containers_group::LxcContainersMessage, menu_routing::VirtualizationMenuMessage,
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
    container_run_state::ContainerRunState,
    container_runtime_facts::ContainerMemoryUse,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    lxc_containers::{LxcConfigFile, LxcContainer, LxcContainerListing},
};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const HOVERED_CONTAINER_NAME: &str = "media";

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: sottomano_toml_config::screen_edges::Position::Top,
        families: vec![IndicatorGroupFamily::LxcContainers],
        messages: [LxcContainersMessage::Detail(
            SnapshotDelivery::fixture_delivered(
                Ok(FamilyDetails {
                    details: vec![
                        LxcContainer {
                            listing: LxcContainerListing {
                                container_name: "backup".to_owned(),
                                run_state: ContainerRunState::Stopped,
                            },
                            memory_in_use: ContainerMemoryUse::Unaccounted,
                            configured_addresses: Vec::new(),
                            config_path: LxcConfigFile::InLxcPath(PathBuf::from(
                                "/var/lib/lxc/backup/config",
                            )),
                        },
                        LxcContainer {
                            listing: LxcContainerListing {
                                container_name: HOVERED_CONTAINER_NAME.to_owned(),
                                run_state: ContainerRunState::Running,
                            },
                            memory_in_use: ContainerMemoryUse::Measured(ByteSize::mib(530)),
                            configured_addresses: vec!["10.0.3.15/24".to_owned()],
                            config_path: LxcConfigFile::InLxcPath(PathBuf::from(
                                "/var/lib/lxc/media/config",
                            )),
                        },
                    ],
                }),
                DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(5))),
            ),
        )]
        .into_iter()
        .map(|message| {
            PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(
                VirtualizationMenuMessage::LxcContainers(message),
            ))
        })
        .collect(),
    }
}

pub fn group(config: &sottomano_toml_config::Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
