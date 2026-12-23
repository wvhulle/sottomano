use std::{collections::HashMap, convert::Infallible, path::PathBuf, time::Duration};

use futures::{Stream, StreamExt, future::ready, stream};
use tokio::fs;
use zbus::{proxy, proxy::CacheProperties};

use crate::{
    PolledSource, ReadCadence, Source,
    backing_service_availability::Availability,
    container_run_state::ContainerRunState,
    container_runtime_facts::ContainerMemoryUse,
    source_loops::poll_loop,
    system_protocol_clients::{
        dbus_desktop_buses::SystemBus,
        inotify_file_presence::path_present,
        sysfs_cgroup_memory::{cgroup2_root, read_cgroup_memory},
    },
};

const WAYDROID_LISTING_POLLING: Duration = SESSION_POLL_PERIOD;

const SESSION_POLL_PERIOD: Duration = Duration::from_secs(5);
const WAYDROID_PAYLOAD_CGROUP: &str = "lxc.payload.waydroid";

#[proxy(
    interface = "id.waydro.ContainerManager",
    default_service = "id.waydro.Container",
    default_path = "/ContainerManager"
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

#[derive(Debug, Clone, Hash)]
pub struct WaydroidProbeSource;

impl Source for WaydroidProbeSource {
    type Value = WaydroidProbe;
    type SourceError = Infallible;

    const NAME: &'static str = "Waydroid presence";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<WaydroidProbe, Self::SourceError>> + Send + 'static {
        let Some(payload_cgroup) = waydroid_payload_cgroup() else {
            return stream::once(ready(Ok(WaydroidProbe {
                container_availability: Availability::Unavailable,
            })))
            .boxed()
            .fuse();
        };
        path_present(payload_cgroup)
            .map(|presence| {
                Ok(WaydroidProbe {
                    container_availability: presence,
                })
            })
            .boxed()
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

fn waydroid_payload_cgroup() -> Option<PathBuf> {
    Some(cgroup2_root()?.join(WAYDROID_PAYLOAD_CGROUP))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaydroidListing {
    pub state: WaydroidState,
}

#[derive(Debug, Clone, Hash)]
pub struct WaydroidListingSource {
    pub system_bus: SystemBus,
}

impl Source for WaydroidListingSource {
    type Value = WaydroidListing;
    type SourceError = Infallible;

    const NAME: &'static str = "Waydroid state";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for WaydroidListingSource {
    const POLL_PERIOD: Duration = WAYDROID_LISTING_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<WaydroidListing, Self::SourceError> {
        let system_bus = self.system_bus.clone();
        {
            let system_bus = system_bus.connection.clone();
            async move { Ok(read_waydroid_listing(&system_bus).await) }
        }
        .await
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
        tracing::debug!(error = %session_failure, "waydroid: no session");
        HashMap::new()
    })
}

async fn read_waydroid_listing(system_bus: &zbus::Connection) -> WaydroidListing {
    let container = match waydroid_payload_cgroup() {
        None => ContainerRunState::Stopped,
        Some(payload_cgroup) => match fs::try_exists(&payload_cgroup).await {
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
        },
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
    let container_memory =
        waydroid_payload_cgroup().and_then(|payload_cgroup| read_cgroup_memory(&payload_cgroup));
    let container = match container_memory {
        Some(_) => ContainerRunState::Running,
        None => ContainerRunState::Stopped,
    };
    let session = waydroid_session(system_bus).await;
    WaydroidReadout {
        state: state_of_session(&session, container),
        memory_in_use: container_memory.map(|sample| sample.current).map_or(
            ContainerMemoryUse::Unaccounted,
            ContainerMemoryUse::Measured,
        ),
    }
}

#[derive(Debug, Clone, Hash)]
pub struct WaydroidReadoutSource {
    pub system_bus: SystemBus,
}

impl Source for WaydroidReadoutSource {
    type Value = WaydroidReadout;
    type SourceError = Infallible;

    const NAME: &'static str = "Waydroid";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for WaydroidReadoutSource {
    const POLL_PERIOD: Duration = WAYDROID_LISTING_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<WaydroidReadout, Self::SourceError> {
        let system_bus = self.system_bus.clone();
        {
            let system_bus = system_bus.connection.clone();
            async move { Ok(read_waydroid(&system_bus).await) }
        }
        .await
    }
}
