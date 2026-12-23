use std::num::NonZeroU32;

use chrono::{DateTime, Utc};
use futures::{Stream, StreamExt, TryFutureExt, stream};
use procfs::process::Process as Proc;
use sottomano_system_ids::{ProcessId, UserId};
use zbus::proxy::CacheProperties;
use zbus_systemd::login1::{ManagerProxy, SessionProxy};

use crate::{
    ReadCadence, Source,
    host_machine_identity::hostname1_os_identity::at_micros,
    login_session_presence::{greetd_greeter_program::greeter_program, logind_manager::session_id},
    non_empty_text::non_empty,
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SystemBus},
    systemd_units_journal::graphical_session_target::DesktopName,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionIdentity {
    pub user: String,
    pub uid: UserId,
    pub seat: String,
    pub virtual_terminal: VirtualTerminal,
    pub login_manager: String,
    pub desktop: DesktopName,
    pub session_type: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VirtualTerminal {
    Console(NonZeroU32),
    NoConsole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareSeat {
    pub seat: String,
}

impl From<&SessionIdentity> for HardwareSeat {
    fn from(identity: &SessionIdentity) -> Self {
        HardwareSeat {
            seat: identity.seat.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionConsole {
    pub virtual_terminal: VirtualTerminal,
}

impl From<&SessionIdentity> for SessionConsole {
    fn from(identity: &SessionIdentity) -> Self {
        SessionConsole {
            virtual_terminal: identity.virtual_terminal,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeaderName {
    Named(String),
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GreeterProgram {
    Identified(String),
    Unidentified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionIdleness {
    IdleSince(DateTime<Utc>),
    Active,
}

#[derive(Debug, Clone, Hash)]
pub struct SessionIdentitySource {
    pub system_bus: SystemBus,
}

impl Source for SessionIdentitySource {
    type Value = SessionIdentity;
    type SourceError = BusReadError;

    const NAME: &'static str = "Session identity";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<SessionIdentity, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        identity_changes(system_bus).try_flatten_stream().fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

async fn identity_changes(
    system_bus: SystemBus,
) -> Result<impl Stream<Item = Result<SessionIdentity, BusReadError>> + Send, BusReadError> {
    let session = own_session(&system_bus.connection).await?;
    let identity = SessionIdentity {
        user: non_empty(session.name().await?).ok_or_else(|| {
            BusReadError::UnexpectedReply("logind session has no user name".to_owned())
        })?,
        uid: UserId::try_from(session.user().await?.0)?,
        seat: non_empty(session.seat().await?.0).ok_or_else(|| {
            BusReadError::UnexpectedReply("logind session has no seat".to_owned())
        })?,
        virtual_terminal: match NonZeroU32::new(session.vt_nr().await?) {
            Some(console) => VirtualTerminal::Console(console),
            None => VirtualTerminal::NoConsole,
        },
        login_manager: session.service().await?,
        desktop: match session.desktop().await {
            Ok(desktop_name) if !desktop_name.is_empty() => DesktopName::Named(desktop_name),
            Ok(_) => DesktopName::Unnamed,
            Err(desktop_failure) => {
                tracing::warn!(error = %desktop_failure, "logind session desktop");
                DesktopName::Unnamed
            }
        },
        session_type: String::new(),
    };
    let changes = session
        .receive_type_property_changed()
        .await
        .map(|_| Ok::<_, BusReadError>(()));
    Ok(changes.triggered_rereads(move || {
        let session = session.clone();
        let identity = identity.clone();
        async move {
            Ok(SessionIdentity {
                session_type: session.type_property().await?,
                ..identity
            })
        }
    }))
}

async fn own_session(system: &zbus::Connection) -> Result<SessionProxy<'static>, BusReadError> {
    let manager = ManagerProxy::builder(system)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let path = manager.get_session(session_id()).await?;
    Ok(SessionProxy::builder(system).path(path).build().await?)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    pub id: String,
    pub scope: String,
    pub leader: ProcessId,
    pub leader_name: LeaderName,
    pub greeter: GreeterProgram,
    pub state: String,
    pub since: DateTime<Utc>,
    pub idleness: SessionIdleness,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionGreeter {
    pub greeter: GreeterProgram,
}

impl From<&SessionInfo> for SessionGreeter {
    fn from(session_info: &SessionInfo) -> Self {
        SessionGreeter {
            greeter: session_info.greeter.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionProcesses {
    pub leader: ProcessId,
    pub leader_name: LeaderName,
    pub scope: String,
}

impl From<&SessionInfo> for SessionProcesses {
    fn from(session_info: &SessionInfo) -> Self {
        SessionProcesses {
            leader: session_info.leader,
            leader_name: session_info.leader_name.clone(),
            scope: session_info.scope.clone(),
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct SessionInfoSource {
    pub system_bus: SystemBus,
}

impl Source for SessionInfoSource {
    type Value = SessionInfo;
    type SourceError = BusReadError;

    const NAME: &'static str = "Login session";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<SessionInfo, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        session_changes(system_bus).try_flatten_stream().fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

async fn session_changes(
    system_bus: SystemBus,
) -> Result<impl Stream<Item = Result<SessionInfo, BusReadError>> + Send, BusReadError> {
    let session = own_session(&system_bus.connection).await?;
    let leader = ProcessId::try_from(session.leader().await?)?;
    let info = SessionInfo {
        id: session.id().await?,
        scope: session.scope().await?,
        leader,
        leader_name: process_name(leader).map_or(LeaderName::Unreadable, LeaderName::Named),
        greeter: greeter_program(leader)
            .map_or(GreeterProgram::Unidentified, GreeterProgram::Identified),
        state: session.state().await?,
        since: at_micros(session.timestamp().await?).ok_or_else(|| {
            BusReadError::UnexpectedReply("logind session start time is out of range".to_owned())
        })?,
        idleness: SessionIdleness::Active,
    };
    let changes = stream::select_all([
        session.receive_state_changed().await.map(drop).boxed(),
        session.receive_idle_hint_changed().await.map(drop).boxed(),
        session
            .receive_idle_since_hint_changed()
            .await
            .map(drop)
            .boxed(),
    ])
    .map(Ok::<_, BusReadError>);
    Ok(changes.triggered_rereads(move || {
        let session = session.clone();
        let info = info.clone();
        async move {
            let idleness = if session.idle_hint().await? {
                at_micros(session.idle_since_hint().await?)
                    .map_or(SessionIdleness::Active, SessionIdleness::IdleSince)
            } else {
                SessionIdleness::Active
            };
            Ok(SessionInfo {
                state: session.state().await?,
                idleness,
                ..info
            })
        }
    }))
}

fn process_name(pid: ProcessId) -> Option<String> {
    let process = Proc::try_from(pid)
        .inspect_err(|proc_failure| {
            tracing::debug!(%pid, error = %proc_failure, "logind session leader unreadable");
        })
        .ok()?;
    let process_stat = process
        .stat()
        .inspect_err(|stat_failure| {
            tracing::debug!(%pid, error = %stat_failure, "logind session leader stat unreadable");
        })
        .ok()?;
    non_empty(process_stat.comm)
}
