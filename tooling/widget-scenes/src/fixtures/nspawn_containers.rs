use std::{
    iter,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

use bytesize::ByteSize;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    virtualization_menu::{
        menu_routing::VirtualizationMenuMessage,
        nspawn_containers_group::{
            NspawnContainersMessage, nspawn_container_row::NspawnContainerMessage,
        },
    },
};
use sottomano_ctl::system_ids::ProcessId;
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::{
    group_indicators::unit_switch::UnitSwitchMessage, group_menus::group_menu_state::GroupMenuTopic,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    container_runtime_facts::{ContainerMemoryUse, ContainerStartTime},
    nspawn_containers::machined_nspawn_containers::{
        ContainerRegistration, NspawnContainer, NspawnContainersReadout, RegisteredContainerMachine,
    },
    systemd_units_journal::unit_active_state::{UnitActiveState, UnitActivity},
};
use sottomano_toml_config::screen_edges::Position;

use crate::showcased_group::MenuSeed;

pub const HOVERED_CONTAINER_NAME: &str = "arr-proton";

fn running_media_container(clock: Clock) -> NspawnContainer {
    NspawnContainer {
        machine_name: HOVERED_CONTAINER_NAME.to_owned(),
        unit_name: "container@arr-proton.service".to_owned(),
        activity: UnitActivity::Running,
        registration: ContainerRegistration::Registered(RegisteredContainerMachine {
            leader_pid: ProcessId::try_from(31_104).unwrap(),
            started_at: ContainerStartTime::StartedAt(clock.wall - Duration::from_hours(26)),
            ip_addresses: vec![
                IpAddr::V4(Ipv4Addr::new(10, 200, 0, 2)),
                IpAddr::V6(Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 2)),
            ],
            root_directory: PathBuf::from("/var/lib/nixos-containers/arr-proton"),
            memory_in_use: ContainerMemoryUse::Measured(ByteSize::mib(612)),
        }),
    }
}

fn running_build_container(clock: Clock) -> NspawnContainer {
    NspawnContainer {
        machine_name: "debian-build".to_owned(),
        unit_name: "systemd-nspawn@debian-build.service".to_owned(),
        activity: UnitActivity::Running,
        registration: ContainerRegistration::Registered(RegisteredContainerMachine {
            leader_pid: ProcessId::try_from(48_211).unwrap(),
            started_at: ContainerStartTime::StartedAt(clock.wall - Duration::from_mins(7)),
            ip_addresses: vec![IpAddr::V4(Ipv4Addr::new(192, 168, 77, 14))],
            root_directory: PathBuf::from("/var/lib/machines/debian-build"),
            memory_in_use: ContainerMemoryUse::Measured(ByteSize::mib(1_840)),
        }),
    }
}

fn stopped_backup_container() -> NspawnContainer {
    NspawnContainer {
        machine_name: "backup-restore".to_owned(),
        unit_name: "container@backup-restore.service".to_owned(),
        activity: UnitActivity::Stopped,
        registration: ContainerRegistration::Unregistered,
    }
}

fn switch_activity(machine_name: &str, activity: UnitActivity) -> NspawnContainersMessage {
    NspawnContainersMessage::Container(
        machine_name.to_owned(),
        NspawnContainerMessage::Switch(UnitSwitchMessage::ActiveState(Ok(Arc::new(
            UnitActiveState { activity },
        )))),
    )
}

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    let containers = vec![
        running_media_container(clock),
        stopped_backup_container(),
        running_build_container(clock),
    ];
    let switch_messages: Vec<NspawnContainersMessage> = containers
        .iter()
        .map(|container| switch_activity(&container.machine_name, container.activity))
        .collect();
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::NspawnContainers],
        messages: iter::once(NspawnContainersMessage::Containers(Ok(Arc::new(
            NspawnContainersReadout { containers },
        ))))
        .chain(switch_messages)
        .map(|message| {
            PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(
                VirtualizationMenuMessage::NspawnContainers(message),
            ))
        })
        .collect(),
    }
}
