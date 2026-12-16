use std::fmt::{Display, Formatter, Result as FmtResult};

use futures::{Stream, StreamExt, TryStreamExt, future::ready, stream};
use zbus::{
    Connection,
    fdo::DBusProxy,
    names::{BusName, OwnedUniqueName},
    proxy::CacheProperties,
};

use crate::{
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
    systemd_units_journal::{ManagerProxy, UnitProxy},
};

const BUS_DRIVER_NAME: &str = "org.freedesktop.DBus";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MessageBus {
    Session,
    System,
}

impl Display for MessageBus {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            MessageBus::Session => "session bus",
            MessageBus::System => "system bus",
        })
    }
}

#[derive(Debug, Clone)]
pub enum BusEvent<Bus> {
    Connected(Bus),
    ConnectionLost(BusConnectionLoss),
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum BusConnectionLoss {
    #[error("connecting failed: {0}")]
    ConnectFailed(zbus::Error),
    #[error(
        "{daemon_unit} closed the connection {unique_name}; `journalctl -b -u {daemon_unit}` says \
         why"
    )]
    DroppedByDaemon {
        unique_name: OwnedUniqueName,
        daemon_unit: String,
    },
}

pub fn session_bus_connection() -> impl Stream<Item = BusEvent<SessionBus>> + Send {
    connection_events(MessageBus::Session, |connection, daemon_unit| SessionBus {
        connection,
        daemon_unit,
    })
}

pub fn system_bus_connection() -> impl Stream<Item = BusEvent<SystemBus>> + Send {
    connection_events(MessageBus::System, |connection, daemon_unit| SystemBus {
        connection,
        daemon_unit,
    })
}

fn connection_events<Bus: Send + 'static>(
    bus: MessageBus,
    wrap_connection: fn(Connection, String) -> Bus,
) -> impl Stream<Item = BusEvent<Bus>> + Send {
    stream::once(connected_with_daemon_unit(bus))
        .map_ok(move |daemon_connection| {
            connected_until_dropped(bus, daemon_connection, wrap_connection).map(Ok)
        })
        .try_flatten()
        .map(|event| match event {
            Ok(event) => event,
            Err(connect_failure) => {
                BusEvent::ConnectionLost(BusConnectionLoss::ConnectFailed(connect_failure))
            }
        })
}

fn connected_until_dropped<Bus>(
    bus: MessageBus,
    DaemonConnection {
        connection,
        daemon_unit,
    }: DaemonConnection,
    wrap_connection: fn(Connection, String) -> Bus,
) -> impl Stream<Item = BusEvent<Bus>> {
    let unique_name = connection
        .unique_name()
        .expect("a message bus assigns every connection a unique name")
        .clone();
    tracing::info!(
        bus = %bus,
        unique_name = %unique_name,
        daemon_unit = %daemon_unit,
        "message bus connected"
    );
    let connected = BusEvent::Connected(wrap_connection(connection.clone(), daemon_unit.clone()));
    let watched_connection = connection;
    let dropped = async move {
        watched_connection.closed().await;
        BusEvent::ConnectionLost(BusConnectionLoss::DroppedByDaemon {
            unique_name,
            daemon_unit,
        })
    };
    stream::once(ready(connected)).chain(stream::once(dropped))
}

struct DaemonConnection {
    connection: Connection,
    daemon_unit: String,
}

async fn connected_with_daemon_unit(bus: MessageBus) -> zbus::Result<DaemonConnection> {
    let connection = match bus {
        MessageBus::Session => Connection::session().await?,
        MessageBus::System => Connection::system().await?,
    };
    let daemon_process = DBusProxy::new(&connection)
        .await?
        .get_connection_unix_process_id(BusName::from_static_str(BUS_DRIVER_NAME)?)
        .await?;
    let daemon_unit_path = ManagerProxy::builder(&connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?
        .get_unit_by_pid(daemon_process)
        .await?;
    let daemon_unit = UnitProxy::builder(&connection)
        .path(daemon_unit_path)
        .cache_properties(CacheProperties::No)
        .build()
        .await?
        .id()
        .await?;
    Ok(DaemonConnection {
        connection,
        daemon_unit,
    })
}
