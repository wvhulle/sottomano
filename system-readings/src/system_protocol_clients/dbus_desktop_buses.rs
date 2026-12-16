use std::{
    collections::HashMap,
    fmt::Display,
    future::ready,
    hash::{Hash, Hasher},
};

use futures::{Stream, StreamExt, TryFutureExt, stream};
use zbus::{
    ObjectPath, OwnedVariant,
    fdo::{self, DBusProxy, IntrospectableProxy},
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
            tracing::warn!("d-bus property {key} has an unexpected type: {type_mismatch}");
            None
        }
        Err(clone_failure) => {
            tracing::warn!("d-bus property {key} could not be copied: {clone_failure}");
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
    Identified(u32),
    #[default]
    Unidentified,
}

impl OwnerProcess {
    pub async fn query_bus_owner(dbus: &DBusProxy<'_>, bus: BusName<'_>) -> Self {
        let described = bus.to_string();
        match dbus.get_connection_credentials(bus).await {
            Ok(credentials) => match credentials.process_id() {
                Some(pid) => Self::Identified(pid),
                None => Self::Unidentified,
            },
            Err(query_failure) => {
                tracing::debug!("{described}: no owner process: {query_failure}");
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
                tracing::warn!("{name}: owner watch: {failure}");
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
                        tracing::warn!("{name}: malformed NameOwnerChanged signal: {args_failure}");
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterfaceOffer {
    ExpectedInterfaceOffered,
    OtherVersionsOffered {
        expected_interface: String,
        offered_versions: Vec<String>,
    },
}

#[must_use]
pub fn interface_offer_among<'names>(
    expected_interface: &str,
    offered_interface_names: impl IntoIterator<Item = &'names str>,
) -> InterfaceOffer {
    let interface_family =
        expected_interface.trim_end_matches(|character: char| character.is_ascii_digit());
    let mut offered_versions = Vec::new();
    for offered_name in offered_interface_names {
        if offered_name == expected_interface {
            return InterfaceOffer::ExpectedInterfaceOffered;
        }
        let same_family =
            offered_name
                .strip_prefix(interface_family)
                .is_some_and(|version_suffix| {
                    version_suffix
                        .chars()
                        .all(|character| character.is_ascii_digit())
                });
        if same_family {
            offered_versions.push(offered_name.to_owned());
        }
    }
    InterfaceOffer::OtherVersionsOffered {
        expected_interface: expected_interface.to_owned(),
        offered_versions,
    }
}

pub async fn introspected_interface_offer(
    connection: &zbus::Connection,
    bus_name: &'static str,
    object_path: &'static str,
    expected_interface: &str,
) -> Result<InterfaceOffer, BusReadError> {
    let introspection = IntrospectableProxy::builder(connection)
        .destination(bus_name)
        .path(object_path)
        .build()
        .await?;
    let introspection_xml = introspection.introspect().await?;
    let object_node =
        zbus_xml::Node::from_reader(introspection_xml.as_bytes()).map_err(|parse_error| {
            BusReadError::UnexpectedReply(format!("{bus_name}: introspection: {parse_error}"))
        })?;
    let offered_names: Vec<String> = object_node
        .interfaces()
        .iter()
        .map(|interface| interface.name().to_string())
        .collect();
    Ok(interface_offer_among(
        expected_interface,
        offered_names.iter().map(String::as_str),
    ))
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
