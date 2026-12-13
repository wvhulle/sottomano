use std::{path::PathBuf, sync::Arc};

use bytesize::ByteSize;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    virtualization_menu::{
        lxc_containers_group::LxcContainersMessage, menu_routing::VirtualizationMenuMessage,
    },
};
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    container_family_snapshots::FamilyDetails,
    container_run_state::ContainerRunState,
    container_runtime_facts::ContainerMemoryUse,
    lxc_containers::{LxcConfigFile, LxcContainer, LxcContainerListing},
};
use sottomano_toml_config::screen_edges::Position;

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const HOVERED_CONTAINER_NAME: &str = "media";

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::LxcContainers],
        messages: [LxcContainersMessage::Detail(Ok(Arc::new(FamilyDetails {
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
        })))]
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
