use std::{
    collections::HashMap,
    convert::Infallible,
    future::ready,
    path::{Path, PathBuf},
    time::Duration,
};

use futures::{Stream, StreamExt};
use tokio::fs;
use zbus::{proxy, proxy::CacheProperties};

use crate::{
    SnapshotFetch, SnapshotSource,
    backing_service_availability::Availability,
    container_run_state::ContainerRunState,
    container_runtime_facts::ContainerMemoryUse,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    system_protocol_clients::{
        dbus_desktop_buses::SystemBus,
        inotify_file_presence::path_present,
        protocol_peer_reconnects::subscribed,
        sysfs_cgroup_memory::{CGROUP_ROOT, read_cgroup_memory},
    },
};

const WAYDROID_LISTING_POLLING: PeriodicPolling = PeriodicPolling::every(SESSION_POLL_PERIOD);

const SESSION_POLL_PERIOD: Duration = Duration::from_secs(5);
const WAYDROID_PAYLOAD_CGROUP: &str = "lxc.payload.waydroid";

#[proxy(
    interface = "id.waydro.ContainerManager",
    default_service = "id.waydro.Container",
    default_path = "/ContainerManager",
    gen_blocking = false
)]
pub trait WaydroidContainerManager {
    fn get_session(&self) -> zbus::Result<HashMap<String, String>>;

    fn stop(&self, quit_session: bool) -> zbus::Result<()>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaydroidState {
    Absent,
    ContainerOnly,
    Session {
        session_state: String,
        user_name: SessionUserName,
        lcd_density: SessionLcdDensity,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionUserName {
    Reported(String),
    Unreported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionLcdDensity {
    Reported(String),
    Unreported,
}

impl WaydroidState {
    #[must_use]
    pub fn container_run_state(&self) -> ContainerRunState {
        match self {
            WaydroidState::Absent => ContainerRunState::Stopped,
            WaydroidState::ContainerOnly | WaydroidState::Session { .. } => {
                ContainerRunState::Running
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaydroidProbe {
    pub container_availability: Availability,
}

impl SnapshotSource for WaydroidProbe {
    type Error = Infallible;
    type StreamInputs = ();

    const NAME: &'static str = "Waydroid presence";

    fn snapshot_stream((): Self::StreamInputs) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        subscribed((), |()| {
            ready(Ok(path_present(waydroid_payload_cgroup()).map(
                |presence| {
                    Ok(WaydroidProbe {
                        container_availability: presence,
                    })
                },
            )))
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}

fn waydroid_payload_cgroup() -> PathBuf {
    Path::new(CGROUP_ROOT).join(WAYDROID_PAYLOAD_CGROUP)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaydroidListing {
    pub state: WaydroidState,
}

impl SnapshotSource for WaydroidListing {
    type Error = Infallible;
    type StreamInputs = SystemBus;

    const NAME: &'static str = "Waydroid state";

    fn snapshot_stream(system_bus: SystemBus) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        WAYDROID_LISTING_POLLING.poll_deliveries(move || {
            let system_bus = system_bus.connection.clone();
            async move { Ok(read_waydroid_listing(&system_bus).await) }
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(WAYDROID_LISTING_POLLING)
    }
}

async fn waydroid_session(system_bus: &zbus::Connection) -> HashMap<String, String> {
    let session = match WaydroidContainerManagerProxy::builder(system_bus)
        .cache_properties(CacheProperties::No)
        .build()
        .await
    {
        Ok(manager) => manager.get_session().await,
        Err(proxy_failure) => Err(proxy_failure),
    };
    session.unwrap_or_else(|session_failure| {
        tracing::debug!("waydroid: no session: {session_failure}");
        HashMap::new()
    })
}

async fn read_waydroid_listing(system_bus: &zbus::Connection) -> WaydroidListing {
    let payload_cgroup = waydroid_payload_cgroup();
    let container = match fs::try_exists(&payload_cgroup).await {
        Ok(true) => ContainerRunState::Running,
        Ok(false) => ContainerRunState::Stopped,
        Err(probe_failure) => {
            tracing::warn!(
                payload_cgroup = %payload_cgroup.display(),
                %probe_failure,
                "waydroid: cannot probe the payload cgroup"
            );
            ContainerRunState::Stopped
        }
    };
    let session = waydroid_session(system_bus).await;
    WaydroidListing {
        state: state_of_session(&session, container),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaydroidReadout {
    pub state: WaydroidState,
    pub memory_in_use: ContainerMemoryUse,
}

fn state_of_session(
    session: &HashMap<String, String>,
    container: ContainerRunState,
) -> WaydroidState {
    if container == ContainerRunState::Stopped {
        return WaydroidState::Absent;
    }
    if session.is_empty() {
        return WaydroidState::ContainerOnly;
    }
    WaydroidState::Session {
        session_state: session
            .get("state")
            .cloned()
            .unwrap_or_else(|| "RUNNING".to_owned()),
        user_name: session
            .get("user_name")
            .cloned()
            .map_or(SessionUserName::Unreported, SessionUserName::Reported),
        lcd_density: session
            .get("lcd_density")
            .cloned()
            .map_or(SessionLcdDensity::Unreported, SessionLcdDensity::Reported),
    }
}

async fn read_waydroid(system_bus: &zbus::Connection) -> WaydroidReadout {
    let payload_cgroup = waydroid_payload_cgroup();
    let container_memory = read_cgroup_memory(&payload_cgroup);
    let container = match container_memory {
        Some(_) => ContainerRunState::Running,
        None => ContainerRunState::Stopped,
    };
    let session = waydroid_session(system_bus).await;
    WaydroidReadout {
        state: state_of_session(&session, container),
        memory_in_use: container_memory.map(|sample| sample.current).into(),
    }
}

impl SnapshotSource for WaydroidReadout {
    type Error = Infallible;
    type StreamInputs = SystemBus;

    const NAME: &'static str = "Waydroid";

    fn snapshot_stream(system_bus: SystemBus) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        WAYDROID_LISTING_POLLING.poll_deliveries(move || {
            let system_bus = system_bus.connection.clone();
            async move { Ok(read_waydroid(&system_bus).await) }
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(WAYDROID_LISTING_POLLING)
    }
}
