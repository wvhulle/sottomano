use futures::{Stream, StreamExt, TryFutureExt, stream};
use tokio::task::spawn_blocking;
use zbus::{OwnedObjectPath, proxy::CacheProperties};
use zbus_systemd::systemd1::{ManagerProxy, ServiceProxy};

use super::{
    SystemdUnitScope, UNIT_INTERFACE, UNIT_PROPERTY_READS_IN_FLIGHT, UnitRow, UnitStateChange,
    ensure_subscribed, state_changed_at, systemd_signal,
};
use crate::{
    ReadCadence, Source,
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::{dbus_change_signals::change_triggers, dbus_desktop_buses::ScopeBus},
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

#[derive(Debug, Clone, Hash)]
pub struct FailedUnitsSource {
    pub scope_bus: ScopeBus,
    pub systemd_unit_scope: SystemdUnitScope,
}

impl Source for FailedUnitsSource {
    type Value = FailedUnits;
    type SourceError = zbus::Error;

    const NAME: &'static str = "Failed systemd units";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<FailedUnits, Self::SourceError>> + Send + 'static {
        let scope = self.systemd_unit_scope;
        watch_failed(self.scope_bus.connection().clone(), scope)
            .try_flatten_stream()
            .map(move |listed| listed.map(|units| FailedUnits { units, scope }))
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

async fn watch_failed(
    connection: zbus::Connection,
    unit_scope: SystemdUnitScope,
) -> zbus::Result<impl Stream<Item = zbus::Result<Vec<FailedUnitInfo>>>> {
    let manager = ManagerProxy::new(&connection).await?;
    ensure_subscribed(&manager).await?;
    let unit_signals = change_triggers(
        &connection,
        [systemd_signal()
            .interface("org.freedesktop.DBus.Properties")
            .member("PropertiesChanged")
            .arg(0, UNIT_INTERFACE)
            .build()?],
    )
    .await?;
    let unit_signals = stream::select_all([
        unit_signals.boxed(),
        manager
            .receive_unit_removed()
            .await?
            .map(|_| Ok(()))
            .boxed(),
        manager.receive_reloading().await?.map(|_| Ok(())).boxed(),
    ]);
    Ok(unit_signals.triggered_rereads(move || {
        let manager = manager.clone();
        async move { failed_units(&manager, unit_scope).await }
    }))
}

async fn failed_units(
    manager: &ManagerProxy<'static>,
    unit_scope: SystemdUnitScope,
) -> zbus::Result<Vec<FailedUnitInfo>> {
    let rows = manager
        .list_units_filtered(vec![FAILED_STATE.to_owned()])
        .await?
        .into_iter()
        .map(UnitRow::from);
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
            tracing::warn!(name = %row.name, error = %join_failure, "failed unit: coredump lookup did not finish");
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
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .inspect_err(|proxy_failure| {
            tracing::warn!(%path, error = %proxy_failure, "failed unit: service proxy");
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
            tracing::debug!(%path, error = %property_failure, "failed unit: no service outcome");
        })
        .ok()
}
