pub mod boot_timeline;
pub mod failed_units;
pub mod graphical_session_target;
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
    hash::Hash,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use chrono::{DateTime, Utc};
use serde::Deserialize;
use zbus::{
    MatchRule,
    match_rule::Builder,
    message, proxy,
    proxy::CacheProperties,
    zvariant::{OwnedObjectPath, Type},
};

use crate::{
    host_machine_identity::hostname1_os_identity::at_micros,
    system_protocol_clients::dbus_desktop_buses::{
        Bus, DesktopBuses, OnBus, ScopeBus, SessionBus, SystemBus,
    },
    systemd_units_journal::journal_record_fields::disjunctive_journal_matches,
};

const SYSTEMD_SERVICE: &str = "org.freedesktop.systemd1";
const MANAGER_INTERFACE: &str = "org.freedesktop.systemd1.Manager";
const UNIT_INTERFACE: &str = "org.freedesktop.systemd1.Unit";
const UNIT_PROPERTY_READS_IN_FLIGHT: usize = 16;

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
    pub const fn bus(self) -> Bus {
        match self {
            SystemdUnitScope::UserSession => Bus::Session,
            SystemdUnitScope::SystemWide => Bus::System,
        }
    }

    #[must_use]
    pub fn scope_bus(self, buses: &DesktopBuses) -> ScopeBus {
        match self {
            SystemdUnitScope::UserSession => ScopeBus::UserSession(SessionBus::from(buses)),
            SystemdUnitScope::SystemWide => ScopeBus::SystemWide(SystemBus::from(buses)),
        }
    }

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

#[proxy(
    interface = "org.freedesktop.systemd1.Manager",
    default_service = "org.freedesktop.systemd1",
    default_path = "/org/freedesktop/systemd1",
    gen_blocking = false
)]
pub trait Manager {
    fn list_units(&self) -> zbus::Result<Vec<UnitRow>>;
    fn list_units_filtered(&self, states: &[&str]) -> zbus::Result<Vec<UnitRow>>;
    fn list_units_by_patterns(
        &self,
        states: &[&str],
        patterns: &[&str],
    ) -> zbus::Result<Vec<UnitRow>>;
    fn list_unit_files_by_patterns(
        &self,
        states: &[&str],
        patterns: &[&str],
    ) -> zbus::Result<Vec<(String, String)>>;
    fn list_jobs(&self) -> zbus::Result<Vec<JobRow>>;
    fn subscribe(&self) -> zbus::Result<()>;
    fn restart_unit(&self, name: &str, mode: &str) -> zbus::Result<OwnedObjectPath>;
    fn start_unit(&self, name: &str, mode: &str) -> zbus::Result<OwnedObjectPath>;
    fn stop_unit(&self, name: &str, mode: &str) -> zbus::Result<OwnedObjectPath>;
    fn get_unit(&self, name: &str) -> zbus::Result<OwnedObjectPath>;
    fn load_unit(&self, name: &str) -> zbus::Result<OwnedObjectPath>;
    #[zbus(signal)]
    fn unit_new(&self, id: String, unit: OwnedObjectPath) -> zbus::Result<()>;
    #[zbus(signal)]
    fn unit_removed(&self, id: String, unit: OwnedObjectPath) -> zbus::Result<()>;
    #[zbus(signal)]
    fn reloading(&self, active: bool) -> zbus::Result<()>;
    #[zbus(signal)]
    fn job_removed(
        &self,
        id: u32,
        job: OwnedObjectPath,
        unit: String,
        result: String,
    ) -> zbus::Result<()>;
    #[zbus(property)]
    fn firmware_timestamp_monotonic(&self) -> zbus::Result<u64>;
    #[zbus(property)]
    fn loader_timestamp_monotonic(&self) -> zbus::Result<u64>;
    #[zbus(property, name = "InitRDTimestampMonotonic")]
    fn initrd_timestamp_monotonic(&self) -> zbus::Result<u64>;
    #[zbus(property)]
    fn userspace_timestamp_monotonic(&self) -> zbus::Result<u64>;
    #[zbus(property)]
    fn finish_timestamp_monotonic(&self) -> zbus::Result<u64>;
    #[zbus(property)]
    fn version(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn system_state(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn userspace_timestamp(&self) -> zbus::Result<u64>;
}

type ExecCommandRow = (String, Vec<String>, bool, u64, u64, u64, u64, u32, i32, i32);

#[proxy(
    interface = "org.freedesktop.systemd1.Service",
    default_service = "org.freedesktop.systemd1",
    gen_blocking = false
)]
trait Service {
    #[zbus(property)]
    fn result(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn exec_main_status(&self) -> zbus::Result<i32>;
    #[zbus(property)]
    fn exec_start(&self) -> zbus::Result<Vec<ExecCommandRow>>;
    #[zbus(property)]
    fn environment(&self) -> zbus::Result<Vec<String>>;
    #[zbus(property)]
    fn user(&self) -> zbus::Result<String>;
    #[zbus(property, name = "Type")]
    fn service_startup_kind(&self) -> zbus::Result<String>;
}

#[proxy(
    interface = "org.freedesktop.systemd1.Unit",
    default_service = "org.freedesktop.systemd1",
    gen_blocking = false
)]
trait Unit {
    #[zbus(property)]
    fn active_state(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn triggered_by(&self) -> zbus::Result<Vec<String>>;
    #[zbus(property)]
    fn active_enter_timestamp(&self) -> zbus::Result<u64>;
    #[zbus(property)]
    fn state_change_timestamp(&self) -> zbus::Result<u64>;
    #[zbus(property)]
    fn inactive_exit_timestamp_monotonic(&self) -> zbus::Result<u64>;
    #[zbus(property)]
    fn active_enter_timestamp_monotonic(&self) -> zbus::Result<u64>;
}

#[derive(Debug, Deserialize, Type)]
#[allow(dead_code)]
struct UnitRow {
    name: String,
    description: String,
    load_state: String,
    active_state: String,
    sub_state: String,
    following: String,
    unit_path: OwnedObjectPath,
    job_id: u32,
    job_type: String,
    job_path: OwnedObjectPath,
}

#[derive(Debug, Deserialize, Type)]
#[allow(dead_code)]
struct JobRow {
    id: u32,
    unit: String,
    job_type: String,
    state: String,
    job_path: OwnedObjectPath,
    unit_path: OwnedObjectPath,
}

const ALREADY_SUBSCRIBED: &str = "org.freedesktop.systemd1.AlreadySubscribed";

impl ManagerProxy<'_> {
    async fn ensure_subscribed(&self) -> zbus::Result<()> {
        match self.subscribe().await {
            Err(zbus::Error::MethodError(name, _, _)) if name == ALREADY_SUBSCRIBED => Ok(()),
            outcome => outcome,
        }
    }
}

pub async fn connect_systemd_bus(unit_scope: SystemdUnitScope) -> zbus::Result<zbus::Connection> {
    match unit_scope {
        SystemdUnitScope::UserSession => zbus::Connection::session().await,
        SystemdUnitScope::SystemWide => zbus::Connection::system().await,
    }
}

fn systemd_signal() -> zbus::Result<Builder<'static>> {
    MatchRule::builder()
        .msg_type(message::Type::Signal)
        .sender(SYSTEMD_SERVICE)
}

fn manager_signal(member: &'static str) -> zbus::Result<MatchRule<'static>> {
    Ok(systemd_signal()?
        .interface(MANAGER_INTERFACE)?
        .member(member)?
        .build())
}

async fn unit_proxy(
    connection: &zbus::Connection,
    path: OwnedObjectPath,
) -> zbus::Result<UnitProxy<'static>> {
    UnitProxy::builder(connection)
        .path(path)?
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
            tracing::debug!(
                "systemd unit {path}: state change timestamp unreadable: {timestamp_failure}"
            );
            UnitStateChange::Unrecorded
        }
    }
}
