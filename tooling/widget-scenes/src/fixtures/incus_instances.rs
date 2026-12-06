use std::time::Duration;

use bytesize::ByteSize;
use sottomano_menus::{
    bottom_end_zone::{
        BottomEndMessage,
        virtualization_menu::{
            incus_instances_group::IncusInstancesMessage, menu_routing::VirtualizationMenuMessage,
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
    incus_instances::{
        DaemonInstance, DaemonInstanceListing, InstanceDaemon, InstanceImageDescription,
        InstanceKind,
    },
};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const HOVERED_INSTANCE_NAME: &str = "build-box";

fn daemon_instance(
    instance_name: &str,
    kind: InstanceKind,
    run_state: ContainerRunState,
    memory_in_use: ContainerMemoryUse,
    global_addresses: &[&str],
    image_description: &str,
) -> DaemonInstance {
    DaemonInstance {
        listing: DaemonInstanceListing {
            instance_name: instance_name.to_owned(),
            project_name: "default".to_owned(),
            kind,
            run_state,
            status_text: match run_state {
                ContainerRunState::Running => "Running",
                ContainerRunState::Stopped => "Stopped",
            }
            .to_owned(),
        },
        memory_in_use,
        global_addresses: global_addresses
            .iter()
            .map(|global_address| (*global_address).to_owned())
            .collect(),
        image_description: InstanceImageDescription::Described(image_description.to_owned()),
    }
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: sottomano_toml_config::screen_edges::Position::Top,
        families: vec![IndicatorGroupFamily::IncusInstances],
        messages: [IncusInstancesMessage::Details(
            InstanceDaemon::Incus,
            SnapshotDelivery::fixture_delivered(
                Ok(FamilyDetails {
                    details: vec![
                        daemon_instance(
                            HOVERED_INSTANCE_NAME,
                            InstanceKind::Container,
                            ContainerRunState::Running,
                            ContainerMemoryUse::Measured(ByteSize::mib(268)),
                            &["10.41.7.23"],
                            "Debian trixie amd64",
                        ),
                        daemon_instance(
                            "fedora-desktop",
                            InstanceKind::VirtualMachine,
                            ContainerRunState::Stopped,
                            ContainerMemoryUse::Unaccounted,
                            &[],
                            "Fedora 43 amd64",
                        ),
                    ],
                }),
                DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(5))),
            ),
        )]
        .into_iter()
        .map(|message| {
            PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(
                VirtualizationMenuMessage::IncusInstances(message),
            ))
        })
        .collect(),
    }
}

pub fn group(config: &sottomano_toml_config::Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
