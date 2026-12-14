use std::{
    collections::HashMap,
    fmt::{Display, Formatter, Result as FmtResult},
    future::ready,
    hash::{Hash, Hasher},
    pin::pin,
};

use futures::{
    Stream, StreamExt,
    future::{Either, select},
    stream,
};
use zbus::{
    fdo::{self, DBusProxy, IntrospectableProxy},
    names::BusName,
    zvariant::OwnedValue,
};

use crate::{
    SourcePresence, backing_service_availability::Availability, non_empty_text::non_empty,
    source_loops::ChangeWatchFailure, system_protocol_clients::peer_subscription::subscribed,
};

pub type Properties = HashMap<String, OwnedValue>;

#[must_use]
pub fn prop<T: TryFrom<OwnedValue>>(properties: &Properties, key: &str) -> Option<T>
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
        match &error {
            zbus::Error::MethodError(name, _, _)
                if SERVICE_ABSENT_ERRORS.contains(&name.as_str()) =>
            {
                BusReadError::Absent
            }
            _ => BusReadError::Bus(error),
        }
    }
}

impl From<fdo::Error> for BusReadError {
    fn from(error: fdo::Error) -> Self {
        match error {
            fdo::Error::ServiceUnknown(_)
            | fdo::Error::NameHasNoOwner(_)
            | fdo::Error::NoReply(_) => BusReadError::Absent,
            other => BusReadError::from(zbus::Error::from(other)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DesktopBusLink {
    #[default]
    Disconnected,
    Connected(DesktopBuses),
}

impl DesktopBusLink {
    #[must_use]
    pub fn connected_buses(&self) -> Option<&DesktopBuses> {
        match self {
            Self::Connected(buses) => Some(buses),
            Self::Disconnected => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DesktopBuses {
    pub session: zbus::Connection,
    pub system: zbus::Connection,
}

impl DesktopBuses {
    pub async fn connect() -> zbus::Result<Self> {
        Ok(Self {
            session: zbus::Connection::session().await?,
            system: zbus::Connection::system().await?,
        })
    }

    pub fn on(&self, bus: Bus) -> &zbus::Connection {
        match bus {
            Bus::Session => &self.session,
            Bus::System => &self.system,
        }
    }

    async fn closed(&self) -> Bus {
        let session = pin!(self.session.closed());
        let system = pin!(self.system.closed());
        match select(session, system).await {
            Either::Left(_) => Bus::Session,
            Either::Right(_) => Bus::System,
        }
    }

    fn unique_names(&self) -> [Option<&str>; 2] {
        [&self.session, &self.system]
            .map(|connection| connection.unique_name().map(|name| name.as_str()))
    }
}

impl PartialEq for DesktopBuses {
    fn eq(&self, other: &Self) -> bool {
        self.unique_names() == other.unique_names()
    }
}

impl Eq for DesktopBuses {}

impl Hash for DesktopBuses {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.unique_names().hash(state);
    }
}

#[derive(Debug, Clone)]
pub struct SessionBus {
    pub connection: zbus::Connection,
}

#[derive(Debug, Clone)]
pub struct SystemBus {
    pub connection: zbus::Connection,
}

impl From<&DesktopBuses> for SessionBus {
    fn from(buses: &DesktopBuses) -> Self {
        Self {
            connection: buses.session.clone(),
        }
    }
}

impl From<&DesktopBuses> for SystemBus {
    fn from(buses: &DesktopBuses) -> Self {
        Self {
            connection: buses.system.clone(),
        }
    }
}

impl From<&DesktopBuses> for DesktopBuses {
    fn from(buses: &DesktopBuses) -> Self {
        buses.clone()
    }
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

#[derive(Debug, Clone)]
pub enum DesktopBusEvent {
    Connected(DesktopBuses),
    Closed(ClosedBus),
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("the {bus} D-Bus connection closed (session {session_name}, system {system_name})")]
pub struct ClosedBus {
    pub bus: Bus,
    pub session_name: String,
    pub system_name: String,
}

pub fn desktop_bus_events() -> impl Stream<Item = Result<DesktopBusEvent, zbus::Error>> + Send {
    subscribed((), |()| connected_until_closed())
}

async fn connected_until_closed()
-> zbus::Result<impl Stream<Item = zbus::Result<DesktopBusEvent>> + Send> {
    let buses = DesktopBuses::connect().await?;
    let [session_name, system_name] = buses
        .unique_names()
        .map(|name| name.unwrap_or_default().to_owned());
    tracing::info!(session = %session_name, system = %system_name, "desktop buses connected");
    let connected = DesktopBusEvent::Connected(buses.clone());
    let disconnected = async move {
        let bus = buses.closed().await;
        DesktopBusEvent::Closed(ClosedBus {
            bus,
            session_name,
            system_name,
        })
    };
    Ok(stream::iter([connected])
        .chain(stream::once(disconnected))
        .map(Ok))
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
        match dbus.get_connection_unix_process_id(bus).await {
            Ok(pid) => Self::Identified(pid),
            Err(query_failure) => {
                tracing::debug!("{described}: no owner process: {query_failure}");
                Self::Unidentified
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bus {
    Session,
    System,
}

impl Display for Bus {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            Bus::Session => "session",
            Bus::System => "system",
        })
    }
}

pub fn name_owned(
    connection: zbus::Connection,
    name: &'static str,
) -> impl Stream<Item = Availability> + Send {
    subscribed(connection, move |connection| {
        owner_changes(connection, name)
    })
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
        .destination(bus_name)?
        .path(object_path)?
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

pub const SERVICE_ABSENT_ERRORS: [&str; 3] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.NoReply",
];

pub fn served_while_connected<ServedStream: Stream + Send>(
    served: ServedStream,
    serving_connection: zbus::Connection,
) -> impl Stream<Item = ServedStream::Item> + Send {
    served.map(move |served_item| {
        let _ = &serving_connection;
        served_item
    })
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
