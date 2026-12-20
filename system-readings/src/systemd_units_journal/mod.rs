pub mod boot_timeline;
pub mod failed_units;
pub mod graphical_session_target;
pub mod journal_bus_daemon_warnings;
pub mod journal_coredumps;
pub mod journal_device_kernel_errors;
pub mod journal_kernel_errors;
pub mod journal_oom_kills;
pub mod journal_previous_shutdown;
pub mod journal_record_fields;
pub mod journal_service_errors;
pub mod journal_startup_history;
pub(crate) mod machined_machine_registry;
pub mod service_commands;
pub mod slow_running_jobs;
pub(crate) mod template_instance_units;
pub mod unit_active_state;
pub mod user_service_manager;

use std::{
    fmt,
    hash::Hash,
    num::ParseIntError,
    str::FromStr,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use zbus::{
    MatchRule, OwnedObjectPath, Type, match_rule::Builder, message, proxy::CacheProperties,
};
use zbus_systemd::systemd1::{ManagerProxy, UnitProxy};

use crate::{
    host_machine_identity::hostname1_os_identity::at_micros,
    system_protocol_clients::dbus_desktop_buses::{OnBus, ScopeBus},
    systemd_units_journal::journal_record_fields::disjunctive_journal_matches,
};

const SYSTEMD_SERVICE: &str = "org.freedesktop.systemd1";
const UNIT_INTERFACE: &str = "org.freedesktop.systemd1.Unit";
const UNIT_PROPERTY_READS_IN_FLIGHT: usize = 16;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(transparent)]
pub struct SystemdJobId(u32);

impl FromStr for SystemdJobId {
    type Err = ParseIntError;

    fn from_str(job_text: &str) -> Result<Self, ParseIntError> {
        job_text.parse().map(SystemdJobId)
    }
}

impl fmt::Display for SystemdJobId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScopedSystemdUnit {
    pub scope: SystemdUnitScope,
    pub unit_name: String,
}

impl<Inputs> OnBus<ScopeBus, Inputs> {
    pub fn connection(&self) -> zbus::Connection {
        self.bus.connection().clone()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemdUnitScope {
    UserSession,
    SystemWide,
}

impl SystemdUnitScope {
    #[must_use]
    pub const fn journal_logged_by_field(self) -> &'static str {
        match self {
            SystemdUnitScope::UserSession => "_SYSTEMD_USER_UNIT",
            SystemdUnitScope::SystemWide => "_SYSTEMD_UNIT",
        }
    }

    const fn journal_logged_about_field(self) -> &'static str {
        match self {
            SystemdUnitScope::UserSession => "USER_UNIT",
            SystemdUnitScope::SystemWide => "UNIT",
        }
    }

    const fn journalctl_scope_flag(self) -> Option<&'static str> {
        match self {
            SystemdUnitScope::UserSession => Some("--user"),
            SystemdUnitScope::SystemWide => None,
        }
    }

    pub fn follow_units_log_args<'unit>(
        self,
        names: impl IntoIterator<Item = &'unit str>,
    ) -> Vec<String> {
        self.journalctl_scope_flag()
            .map(String::from)
            .into_iter()
            .chain(["-x", "-b", "-n", "all", "-f"].map(String::from))
            .chain(disjunctive_journal_matches(
                names.into_iter().flat_map(|name| self.unit_matches(name)),
            ))
            .collect()
    }

    fn unit_matches(self, name: &str) -> [String; 4] {
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        [
            format!("{}={name}", self.journal_logged_by_field()),
            format!("{}={name}", self.journal_logged_about_field()),
            format!("SYSLOG_IDENTIFIER={stem}"),
            format!("SYSLOG_IDENTIFIER={stem}-start"),
        ]
    }
}

type UnitListing = (
    String,
    String,
    String,
    String,
    String,
    String,
    OwnedObjectPath,
    u32,
    String,
    OwnedObjectPath,
);

type JobListing = (
    u32,
    String,
    String,
    String,
    OwnedObjectPath,
    OwnedObjectPath,
);

#[derive(Debug)]
struct UnitRow {
    name: String,
    load_state: String,
    active_state: String,
    unit_path: OwnedObjectPath,
}

impl From<UnitListing> for UnitRow {
    fn from(
        (
            name,
            _description,
            load_state,
            active_state,
            _sub_state,
            _following,
            unit_path,
            _job_id,
            _job_type,
            _job_path,
        ): UnitListing,
    ) -> Self {
        UnitRow {
            name,
            load_state,
            active_state,
            unit_path,
        }
    }
}

#[derive(Debug)]
struct JobRow {
    id: SystemdJobId,
    unit: String,
    job_type: String,
    state: String,
    unit_path: OwnedObjectPath,
}

impl From<JobListing> for JobRow {
    fn from((id, unit, job_type, state, _job_path, unit_path): JobListing) -> Self {
        JobRow {
            id: SystemdJobId(id),
            unit,
            job_type,
            state,
            unit_path,
        }
    }
}

const ALREADY_SUBSCRIBED: &str = "org.freedesktop.systemd1.AlreadySubscribed";

pub(crate) async fn ensure_subscribed(manager: &ManagerProxy<'_>) -> zbus::Result<()> {
    match manager.subscribe().await {
        Err(zbus::Error::MethodError(name, _, _)) if name == ALREADY_SUBSCRIBED => Ok(()),
        outcome => outcome,
    }
}

fn systemd_signal() -> Builder<'static> {
    MatchRule::builder()
        .msg_type(message::Type::Signal)
        .sender(SYSTEMD_SERVICE)
}

async fn unit_proxy(
    connection: &zbus::Connection,
    path: OwnedObjectPath,
) -> zbus::Result<UnitProxy<'static>> {
    UnitProxy::builder(connection)
        .path(path)
        .cache_properties(CacheProperties::No)
        .build()
        .await
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemdTimestamp {
    Unset,
    At(DateTime<Utc>),
}

fn realtime_usec_timestamp(realtime_usec: u64) -> SystemdTimestamp {
    at_micros(realtime_usec).map_or(SystemdTimestamp::Unset, SystemdTimestamp::At)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnitStateChange {
    Unrecorded,
    At(SystemTime),
}

async fn state_changed_at(connection: &zbus::Connection, path: OwnedObjectPath) -> UnitStateChange {
    let timestamp_read = async {
        unit_proxy(connection, path.clone())
            .await?
            .state_change_timestamp()
            .await
    };
    match timestamp_read.await {
        Ok(0) => UnitStateChange::Unrecorded,
        Ok(state_change_usec) => {
            UnitStateChange::At(UNIX_EPOCH + Duration::from_micros(state_change_usec))
        }
        Err(timestamp_failure) => {
            tracing::debug!(%path, error = %timestamp_failure, "systemd unit: state change timestamp unreadable");
            UnitStateChange::Unrecorded
        }
    }
}
