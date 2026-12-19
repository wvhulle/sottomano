use std::{
    collections::HashMap,
    fmt::Display,
    future::ready,
    hash::{Hash, Hasher},
};

use futures::{Stream, StreamExt, TryFutureExt, stream};
use sottomano_ctl::system_ids::{NotAProcessId, NotAUserId, ProcessId};
use zbus::{
    ObjectPath, OwnedVariant,
    fdo::{self, DBusProxy},
    names::BusName,
    object_server::Interface,
};

use crate::{
    SourcePresence, backing_service_availability::Availability, non_empty_text::non_empty,
    source_loops::ChangeWatchFailure,
    system_protocol_clients::bus_connection_lifecycle::BusDaemonUnit,
};

pub type Properties = HashMap<String, OwnedVariant>;

#[must_use]
pub fn prop<T: TryFrom<OwnedVariant>>(properties: &Properties, key: &str) -> Option<T>
where
    T::Error: Display,
{
    match properties.get(key)?.try_clone().map(T::try_from) {
        Ok(Ok(converted)) => Some(converted),
        Ok(Err(type_mismatch)) => {
            tracing::warn!(%key, %type_mismatch, "d-bus property has an unexpected type");
            None
        }
        Err(clone_failure) => {
            tracing::warn!(%key, error = %clone_failure, "d-bus property could not be copied");
            None
        }
    }
}

#[must_use]
pub fn text_prop(properties: &Properties, key: &str) -> Option<String> {
    non_empty(prop(properties, key)?)
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum BusReadError {
    #[error("service not running")]
    Absent,
    #[error(transparent)]
    Bus(zbus::Error),
    #[error("change watch: {0}")]
    ChangeWatch(#[from] ChangeWatchFailure),
    #[error("unexpected reply: {0}")]
    UnexpectedReply(String),
    #[error(transparent)]
    NotAProcess(#[from] NotAProcessId),
    #[error(transparent)]
    NotAUser(#[from] NotAUserId),
}

impl From<zbus::Error> for BusReadError {
    fn from(error: zbus::Error) -> Self {
        match error {
            zbus::Error::FDO(standard_error) => BusReadError::from(*standard_error),
            other => BusReadError::Bus(other),
        }
    }
}

impl From<fdo::Error> for BusReadError {
    fn from(error: fdo::Error) -> Self {
        match error {
            fdo::Error::ServiceUnknown(_)
            | fdo::Error::NameHasNoOwner(_)
            | fdo::Error::NoReply(_) => BusReadError::Absent,
            other => BusReadError::Bus(zbus::Error::from(other)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SessionBus {
    pub connection: zbus::Connection,
    pub daemon_unit: BusDaemonUnit,
}

#[derive(Debug, Clone)]
pub struct SystemBus {
    pub connection: zbus::Connection,
    pub daemon_unit: BusDaemonUnit,
}

impl PartialEq for SessionBus {
    fn eq(&self, other: &Self) -> bool {
        self.connection.unique_name() == other.connection.unique_name()
    }
}

impl Eq for SessionBus {}

impl Hash for SessionBus {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.connection
            .unique_name()
            .map(|name| name.as_str())
            .hash(state);
    }
}

impl PartialEq for SystemBus {
    fn eq(&self, other: &Self) -> bool {
        self.connection.unique_name() == other.connection.unique_name()
    }
}

impl Eq for SystemBus {}

impl Hash for SystemBus {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.connection
            .unique_name()
            .map(|name| name.as_str())
            .hash(state);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ScopeBus {
    UserSession(SessionBus),
    SystemWide(SystemBus),
}

impl ScopeBus {
    pub const fn connection(&self) -> &zbus::Connection {
        match self {
            ScopeBus::UserSession(session_bus) => &session_bus.connection,
            ScopeBus::SystemWide(system_bus) => &system_bus.connection,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OnBus<Bus, BusInputs> {
    pub bus: Bus,
    pub inputs: BusInputs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OwnerProcess {
    Identified(ProcessId),
    #[default]
    Unidentified,
}

impl OwnerProcess {
    pub async fn query_bus_owner(dbus: &DBusProxy<'_>, bus: BusName<'_>) -> Self {
        let described = bus.to_string();
        match dbus.get_connection_credentials(bus).await {
            Ok(credentials) => match credentials.process_id() {
                Some(raw_pid) => match ProcessId::try_from(raw_pid) {
                    Ok(pid) => Self::Identified(pid),
                    Err(not_a_process) => {
                        tracing::debug!(bus = %described, error = %not_a_process, "bus owner reports no process");
                        Self::Unidentified
                    }
                },
                None => Self::Unidentified,
            },
            Err(query_failure) => {
                tracing::debug!(%described, error = %query_failure, "no owner process");
                Self::Unidentified
            }
        }
    }
}

pub fn name_owned(
    connection: zbus::Connection,
    name: &'static str,
) -> impl Stream<Item = Availability> + Send {
    owner_changes(connection, name)
        .try_flatten_stream()
        .map(move |owned| {
            owned.unwrap_or_else(|failure| {
                tracing::warn!(%name, error = %failure, "owner watch");
                Availability::Unavailable
            })
        })
}

async fn owner_changes(
    connection: zbus::Connection,
    name: &'static str,
) -> zbus::Result<impl Stream<Item = zbus::Result<Availability>> + Send> {
    let dbus = DBusProxy::new(&connection).await?;
    let owned = if dbus.name_has_owner(BusName::try_from(name)?).await? {
        Availability::Available
    } else {
        Availability::Unavailable
    };
    let changes = dbus
        .receive_name_owner_changed_with_args(&[(0, name)])
        .await?
        .filter_map(move |signal| {
            ready(
                signal
                    .args()
                    .inspect_err(|args_failure| {
                        tracing::warn!(%name, error = %args_failure, "malformed NameOwnerChanged signal");
                    })
                    .ok()
                    .map(|args| match args.new_owner().as_ref() {
                        Some(_) => Availability::Available,
                        None => Availability::Unavailable,
                    }),
            )
        });
    Ok(stream::iter([owned]).chain(changes).map(Ok))
}

pub async fn serve_object<Object: Interface>(
    connection: &zbus::Connection,
    path: &'static str,
    object: Object,
) -> zbus::Result<()> {
    match connection.object_server().at(path, object).await? {
        None => Ok(()),
        Some(_) => Err(zbus::Error::InterfaceExists(
            Object::name(),
            ObjectPath::from_static_str(path)?,
        )),
    }
}

impl From<BusReadError> for SourcePresence {
    fn from(failure: BusReadError) -> Self {
        match failure {
            BusReadError::Absent => SourcePresence::Absent,
            _ => SourcePresence::Present,
        }
    }
}

impl From<zbus::Error> for SourcePresence {
    fn from(_failure: zbus::Error) -> Self {
        SourcePresence::Present
    }
}
