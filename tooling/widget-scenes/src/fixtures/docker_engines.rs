use std::{path::PathBuf, time::Duration};

use bytesize::ByteSize;
use sottomano_menus::{
    bottom_end_zone::{
        BottomEndMessage,
        virtualization_menu::{
            docker_engines_group::DockerEnginesMessage, menu_routing::VirtualizationMenuMessage,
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
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    docker_container_engine::DockerEngineReadout,
    podman_container_engine::libpod_running_containers::{
        ContainerCiIdentity, EngineContainers, EngineListing, RunningContainer, StoppedContainer,
    },
    system_protocol_clients::procfs_process_tree::ProcessTreeCpuLoad,
};
use sottomano_toml_config::{Config, screen_edges::Position};
use uom::si::{f64::Ratio, ratio::percent};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const ROOTFUL_DOCKER_SOCKET: &str = "/run/docker.sock";
pub const HOVERED_CONTAINER_ID: &str = "postgres";
const ROOTLESS_DOCKER_SOCKET: &str = "/run/user/1000/docker.sock";

fn service_container(
    container_name: &str,
    image: &str,
    busy_share_percent: f64,
    resident_memory: ByteSize,
    clock: Clock,
) -> RunningContainer {
    RunningContainer {
        id: container_name.to_owned(),
        container_name: container_name.to_owned(),
        shown_name: container_name.to_owned(),
        image: image.to_owned(),
        started_at: clock.wall - Duration::from_hours(30),
        ci_identity: ContainerCiIdentity::NotWoodpecker,
        cpu_load: ProcessTreeCpuLoad::BusyShare(Ratio::new::<percent>(busy_share_percent)),
        resident_memory,
    }
}

fn delivered(socket_path: &str, listing: EngineListing) -> DockerEnginesMessage {
    DockerEnginesMessage::Readout(
        PathBuf::from(socket_path),
        SnapshotDelivery::fixture_delivered(
            Ok(DockerEngineReadout {
                engine_listing: listing,
            }),
            DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(5))),
        ),
    )
}

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    let readouts = [
        delivered(
            ROOTFUL_DOCKER_SOCKET,
            EngineListing {
                running: EngineContainers {
                    containers: vec![
                        service_container(
                            "grafana",
                            "grafana/grafana:11.3.0",
                            0.8,
                            ByteSize::mib(184),
                            clock,
                        ),
                        service_container(
                            HOVERED_CONTAINER_ID,
                            "postgres:17",
                            2.4,
                            ByteSize::mib(412),
                            clock,
                        ),
                    ],
                },
                stopped: vec![StoppedContainer {
                    id: "migrations".to_owned(),
                    container_name: "migrations".to_owned(),
                    shown_name: "migrations".to_owned(),
                    image: "flyway/flyway:11".to_owned(),
                    stopped_at: clock.wall - Duration::from_hours(2),
                }],
            },
        ),
        delivered(
            ROOTLESS_DOCKER_SOCKET,
            EngineListing {
                running: EngineContainers {
                    containers: Vec::new(),
                },
                stopped: Vec::new(),
            },
        ),
    ];
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::DockerEngines],
        messages: readouts
            .into_iter()
            .map(|message| {
                PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(
                    VirtualizationMenuMessage::DockerEngines(message),
                ))
            })
            .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
