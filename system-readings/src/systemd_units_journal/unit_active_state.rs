use std::pin::pin;

use futures::{Stream, StreamExt, TryFutureExt, TryStreamExt, stream};
use tokio::select;
use zbus::{
    OwnedObjectPath,
    proxy::{CacheProperties, PropertyStream},
};
use zbus_systemd::systemd1::{ManagerProxy, UnitProxy};

use super::{ScopedSystemdUnit, UNIT_PROPERTY_READS_IN_FLIGHT, ensure_subscribed, unit_proxy};
use crate::{
    ReadCadence, Source, backing_service_availability::Availability,
    container_run_state::RunChange, source_loops::ChangeTriggerStreams,
    system_protocol_clients::dbus_desktop_buses::ScopeBus,
};

const JOB_DONE: &str = "done";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnitActivity {
    Running,
    Starting,
    Stopping,
    Stopped,
}

impl From<&str> for UnitActivity {
    fn from(active_state: &str) -> Self {
        match active_state {
            "active" | "reloading" | "refreshing" => Self::Running,
            "activating" => Self::Starting,
            "deactivating" => Self::Stopping,
            _ => Self::Stopped,
        }
    }
}

impl UnitActivity {
    #[must_use]
    pub fn press_change(self) -> RunChange {
        match self {
            Self::Running | Self::Starting => RunChange::Stop,
            Self::Stopping | Self::Stopped => RunChange::Start,
        }
    }
}

impl RunChange {
    #[must_use]
    pub fn pending_activity(self) -> UnitActivity {
        match self {
            Self::Start => UnitActivity::Starting,
            Self::Stop => UnitActivity::Stopping,
        }
    }

    #[must_use]
    pub fn settled_activity(self) -> UnitActivity {
        match self {
            Self::Start => UnitActivity::Running,
            Self::Stop => UnitActivity::Stopped,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitActiveState {
    pub activity: UnitActivity,
}

#[derive(Debug, Clone, Hash)]
pub struct UnitActiveStateSource {
    pub scope_bus: ScopeBus,
    pub scoped_systemd_unit: ScopedSystemdUnit,
}

impl Source for UnitActiveStateSource {
    type Value = UnitActiveState;
    type SourceError = zbus::Error;

    const NAME: &'static str = "Systemd unit activity";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<UnitActiveState, Self::SourceError>> + Send + 'static {
        unit_activity(&self.scope_bus, &self.scoped_systemd_unit)
            .map(|activity| activity.map(|activity| UnitActiveState { activity }))
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

pub fn unit_running(
    scope_bus: &ScopeBus,
    unit: &ScopedSystemdUnit,
) -> impl Stream<Item = Availability> + Send + use<> {
    unit_activity(scope_bus, unit).map(|activity| match activity {
        Ok(UnitActivity::Running) => Availability::Available,
        Ok(_) => Availability::Unavailable,
        Err(activity_error) => {
            tracing::warn!(error = %activity_error, "systemd unit activity");
            Availability::Unavailable
        }
    })
}

pub fn unit_or_trigger_running(
    scope_bus: &ScopeBus,
    unit: &ScopedSystemdUnit,
) -> impl Stream<Item = zbus::Result<Availability>> + Send + use<> {
    reachability_changes(scope_bus.connection().clone(), unit.unit_name.clone())
        .try_flatten_stream()
}

async fn reachability_changes(
    connection: zbus::Connection,
    unit: String,
) -> zbus::Result<impl Stream<Item = zbus::Result<Availability>> + Send> {
    let manager = ManagerProxy::new(&connection).await?;
    ensure_subscribed(&manager).await?;
    let service_path = manager.load_unit(unit).await?;
    let trigger_names = unit_proxy(&connection, service_path.clone())
        .await?
        .triggered_by()
        .await?;
    let trigger_paths: Vec<_> = stream::iter(trigger_names)
        .map(|trigger_name| {
            let manager = manager.clone();
            async move { manager.load_unit(trigger_name).await }
        })
        .buffered(UNIT_PROPERTY_READS_IN_FLIGHT)
        .try_collect()
        .await?;
    let watched_units: Vec<UnitProxy<'static>> =
        stream::iter([service_path].into_iter().chain(trigger_paths))
            .map(|unit_path| unit_at(connection.clone(), unit_path))
            .buffered(UNIT_PROPERTY_READS_IN_FLIGHT)
            .try_collect()
            .await?;
    let changes = stream::select_all(
        stream::iter(watched_units.clone())
            .map(active_state_changes)
            .buffered(UNIT_PROPERTY_READS_IN_FLIGHT)
            .collect::<Vec<_>>()
            .await,
    )
    .map(|_| Ok::<_, zbus::Error>(()));
    Ok(changes.triggered_rereads(move || reachability(watched_units.clone())))
}

async fn unit_at(
    connection: zbus::Connection,
    unit_path: OwnedObjectPath,
) -> zbus::Result<UnitProxy<'static>> {
    UnitProxy::builder(&connection)
        .path(unit_path)
        .build()
        .await
}

async fn active_state_changes(unit: UnitProxy<'_>) -> PropertyStream<'_, String> {
    unit.receive_active_state_changed().await
}

async fn unit_active_state(unit: UnitProxy<'_>) -> zbus::Result<String> {
    unit.active_state().await
}

async fn reachability(watched_units: Vec<UnitProxy<'static>>) -> zbus::Result<Availability> {
    let active_states: Vec<String> = stream::iter(watched_units)
        .map(unit_active_state)
        .buffered(UNIT_PROPERTY_READS_IN_FLIGHT)
        .try_collect()
        .await?;
    Ok(
        if active_states
            .iter()
            .any(|active_state| UnitActivity::from(active_state.as_str()) == UnitActivity::Running)
        {
            Availability::Available
        } else {
            Availability::Unavailable
        },
    )
}

fn unit_activity(
    scope_bus: &ScopeBus,
    unit: &ScopedSystemdUnit,
) -> impl Stream<Item = zbus::Result<UnitActivity>> + Send + use<> {
    activity_changes(scope_bus.connection().clone(), unit.unit_name.clone()).try_flatten_stream()
}

async fn activity_changes(
    connection: zbus::Connection,
    unit: String,
) -> zbus::Result<impl Stream<Item = zbus::Result<UnitActivity>> + Send> {
    let manager = ManagerProxy::new(&connection).await?;
    ensure_subscribed(&manager).await?;
    let unit_path = manager.load_unit(unit).await?;
    let unit = UnitProxy::builder(&connection)
        .path(unit_path)
        .build()
        .await?;
    let changes = unit
        .receive_active_state_changed()
        .await
        .map(|_| Ok::<_, zbus::Error>(()));
    Ok(changes.triggered_rereads(move || {
        let unit = unit.clone();
        async move {
            unit.active_state()
                .await
                .map(|state| UnitActivity::from(state.as_str()))
        }
    }))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitControl {
    pub scope_bus: ScopeBus,
    pub unit: String,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum UnitChangeFailure {
    #[error("the job ended {job_result}")]
    JobEnded { job_result: String },
    #[error("the systemd call failed: {0}")]
    Bus(#[from] zbus::Error),
}

impl UnitControl {
    pub async fn apply(self, change: RunChange) -> Result<(), UnitChangeFailure> {
        let job_result = self.job_result(change).await?;
        if job_result == JOB_DONE {
            Ok(())
        } else {
            Err(UnitChangeFailure::JobEnded { job_result })
        }
    }

    async fn job_result(&self, change: RunChange) -> zbus::Result<String> {
        let manager = ManagerProxy::builder(self.scope_bus.connection())
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        ensure_subscribed(&manager).await?;
        let mut removed_jobs = manager.receive_job_removed().await?;
        let mut removed_meanwhile = Vec::new();
        let mut requested = pin!(async {
            match change {
                RunChange::Start => {
                    manager
                        .start_unit(self.unit.clone(), "replace".to_owned())
                        .await
                }
                RunChange::Stop => {
                    manager
                        .stop_unit(self.unit.clone(), "replace".to_owned())
                        .await
                }
            }
        });
        let job = loop {
            select! {
                job = &mut requested => break job?,
                Some(removed) = removed_jobs.next() => removed_meanwhile.push(removed),
            }
        };
        let mut removed_jobs = stream::iter(removed_meanwhile).chain(removed_jobs);
        while let Some(removed) = removed_jobs.next().await {
            let removed = removed.args()?;
            if *removed.job() == job {
                return Ok(removed.result().clone());
            }
        }
        Err(zbus::Error::Failure(format!(
            "{} job watch ended",
            self.unit
        )))
    }
}
