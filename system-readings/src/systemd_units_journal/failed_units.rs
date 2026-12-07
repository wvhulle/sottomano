use futures::{Stream, StreamExt, TryStreamExt, stream};
use tokio::task::spawn_blocking;
use zbus::{proxy::CacheProperties, zvariant::OwnedObjectPath};

use super::{
    ManagerProxy, ServiceProxy, SystemdUnitScope, UNIT_INTERFACE, UNIT_PROPERTY_READS_IN_FLIGHT,
    UnitRow, UnitStateChange, manager_signal, state_changed_at, systemd_signal,
};
use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::{ChangeTriggerStreams, DeliveryCadence},
    system_protocol_clients::{
        dbus_change_signals::change_triggers,
        dbus_desktop_buses::{OnBus, ScopeBus},
        protocol_peer_reconnects::subscribed,
    },
    systemd_units_journal::{
        journal_coredumps::CoredumpEntry, journal_record_fields::JournalPriority,
    },
};

pub const UNIT_FAILURE_PRIORITY: JournalPriority = JournalPriority::Warning;

const FAILED_STATE: &str = "failed";
const CORE_DUMP_RESULT: &str = "core-dump";

#[derive(Debug, Clone)]
pub struct ServiceOutcome {
    pub result: String,
    pub exit_status: i32,
}

#[derive(Debug, Clone)]
pub struct FailedUnitInfo {
    pub name: String,
    pub ending: ServiceEnding,
    pub at: UnitStateChange,
}

#[derive(Debug, Clone)]
pub enum ServiceEnding {
    Unreported,
    Ended(ServiceOutcome),
    CoreDumped {
        outcome: ServiceOutcome,
        coredump: CoredumpEntry,
    },
}

#[derive(Debug, Clone)]
pub struct FailedUnits {
    pub units: Vec<FailedUnitInfo>,
    pub scope: SystemdUnitScope,
}

impl FailedUnits {
    #[must_use]
    pub fn follow_log_args(&self) -> Vec<String> {
        self.scope
            .follow_units_log_args(self.units.iter().map(|unit| unit.name.as_str()))
    }
}

#[derive(Debug, Clone)]
pub struct FailedUnitRestart {
    pub unit_scope: SystemdUnitScope,
    pub unit: String,
}

impl SnapshotSource for FailedUnits {
    type Error = zbus::Error;
    type StreamInputs = OnBus<ScopeBus, SystemdUnitScope>;

    const NAME: &'static str = "Failed systemd units";

    fn snapshot_stream(
        systemd: OnBus<ScopeBus, SystemdUnitScope>,
    ) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        let scope = systemd.inputs;
        subscribed(systemd.connection(), move |connection| {
            watch_failed(connection, scope)
        })
        .map(move |listed| listed.map(|units| FailedUnits { units, scope }))
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}

async fn watch_failed(
    connection: zbus::Connection,
    unit_scope: SystemdUnitScope,
) -> zbus::Result<impl Stream<Item = zbus::Result<Vec<FailedUnitInfo>>>> {
    let manager = ManagerProxy::builder(&connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    manager.ensure_subscribed().await?;
    let unit_signals = change_triggers(
        &connection,
        [
            systemd_signal()?
                .interface("org.freedesktop.DBus.Properties")?
                .member("PropertiesChanged")?
                .arg(0, UNIT_INTERFACE)?
                .build(),
            manager_signal("UnitRemoved")?,
            manager_signal("Reloading")?,
        ],
    )
    .await?;
    Ok(unit_signals.triggered_rereads(move || {
        let manager = manager.clone();
        async move { failed_units(&manager, unit_scope).await }
    }))
}

async fn failed_units(
    manager: &ManagerProxy<'static>,
    unit_scope: SystemdUnitScope,
) -> zbus::Result<Vec<FailedUnitInfo>> {
    let rows = manager.list_units_filtered(&[FAILED_STATE]).await?;
    let connection = manager.inner().connection();
    Ok(stream::iter(rows)
        .map(|row| failed_unit(connection, unit_scope, row))
        .buffered(UNIT_PROPERTY_READS_IN_FLIGHT)
        .collect()
        .await)
}

async fn failed_unit(
    connection: &zbus::Connection,
    unit_scope: SystemdUnitScope,
    row: UnitRow,
) -> FailedUnitInfo {
    let ending = service_ending(connection, unit_scope, &row).await;
    FailedUnitInfo {
        at: state_changed_at(connection, row.unit_path).await,
        ending,
        name: row.name,
    }
}

async fn service_ending(
    connection: &zbus::Connection,
    unit_scope: SystemdUnitScope,
    row: &UnitRow,
) -> ServiceEnding {
    let Some(outcome) = service_outcome(connection, row.unit_path.clone()).await else {
        return ServiceEnding::Unreported;
    };
    if outcome.result != CORE_DUMP_RESULT {
        return ServiceEnding::Ended(outcome);
    }
    let name = row.name.clone();
    let coredump = spawn_blocking(move || CoredumpEntry::latest_of_unit(unit_scope, &name))
        .await
        .inspect_err(|join_failure| {
            tracing::warn!(
                "failed unit {}: coredump lookup did not finish: {join_failure}",
                row.name
            );
        })
        .ok()
        .flatten();
    match coredump {
        Some(coredump) => ServiceEnding::CoreDumped { outcome, coredump },
        None => ServiceEnding::Ended(outcome),
    }
}

async fn service_outcome(
    connection: &zbus::Connection,
    path: OwnedObjectPath,
) -> Option<ServiceOutcome> {
    let service = ServiceProxy::builder(connection)
        .path(path.clone())
        .inspect_err(|path_failure| {
            tracing::warn!("failed unit {path}: invalid object path: {path_failure}");
        })
        .ok()?
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .inspect_err(|proxy_failure| {
            tracing::warn!("failed unit {path}: service proxy: {proxy_failure}");
        })
        .ok()?;
    let service_read = async {
        Ok::<_, zbus::Error>(ServiceOutcome {
            result: service.result().await?,
            exit_status: service.exec_main_status().await?,
        })
    };
    service_read
        .await
        .inspect_err(|property_failure| {
            tracing::debug!("failed unit {path}: no service outcome: {property_failure}");
        })
        .ok()
}
