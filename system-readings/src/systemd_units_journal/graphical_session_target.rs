use std::env;

use futures::{Stream, stream};
use sottomano_compositors::compositor_connection::compositor_version;
use zbus::proxy::CacheProperties;

use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::{ChangeTriggerStreams, DeliveryCadence},
    non_empty_text::non_empty,
    system_protocol_clients::{
        dbus_change_signals::change_triggers,
        dbus_desktop_buses::{BusReadError, SessionBus},
        protocol_peer_reconnects::subscribed,
    },
    systemd_units_journal::{
        ManagerProxy, SystemdTimestamp, UNIT_INTERFACE, UnitProxy, realtime_usec_timestamp,
        systemd_signal,
    },
};

const GRAPHICAL_TARGET: &str = "graphical-session.target";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicalSession {
    pub current_desktop: DesktopName,
    pub session_desktop: DesktopName,
    pub compositor_version: String,
    pub wayland_display: String,
    pub x11_display: Xwayland,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesktopName {
    Named(String),
    Unnamed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Xwayland {
    Serving(String),
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphicalSessionTarget {
    pub state: String,
    pub reached_at: SystemdTimestamp,
}

impl SnapshotSource for GraphicalSession {
    type Error = BusReadError;
    type StreamInputs = ();

    const NAME: &'static str = "Where apps connect to it";

    fn snapshot_stream((): ()) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        stream::once(Self::read())
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::SingleRead
    }
}

impl GraphicalSession {
    async fn read() -> Result<Self, BusReadError> {
        let compositor_version = compositor_version().await.ok_or(BusReadError::Absent)?;
        Ok(Self {
            current_desktop: session_environment_variable("XDG_CURRENT_DESKTOP")
                .map_or(DesktopName::Unnamed, DesktopName::Named),
            session_desktop: session_environment_variable("XDG_SESSION_DESKTOP")
                .map_or(DesktopName::Unnamed, DesktopName::Named),
            compositor_version,
            wayland_display: session_environment_variable("WAYLAND_DISPLAY")
                .ok_or(BusReadError::Absent)?,
            x11_display: session_environment_variable("DISPLAY")
                .map_or(Xwayland::Absent, Xwayland::Serving),
        })
    }
}

fn session_environment_variable(variable_name: &str) -> Option<String> {
    match env::var(variable_name) {
        Ok(value) => non_empty(value),
        Err(env::VarError::NotPresent) => None,
        Err(unicode_failure @ env::VarError::NotUnicode(_)) => {
            tracing::warn!("graphical session: {variable_name}: {unicode_failure}");
            None
        }
    }
}

impl SnapshotSource for GraphicalSessionTarget {
    type Error = BusReadError;
    type StreamInputs = SessionBus;

    const NAME: &'static str = "Desktop startup progress";

    fn snapshot_stream(session_bus: SessionBus) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        subscribed(session_bus, target_changes)
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}

async fn target_changes(
    session_bus: SessionBus,
) -> Result<impl Stream<Item = Result<GraphicalSessionTarget, BusReadError>> + Send, BusReadError> {
    let manager = ManagerProxy::builder(&session_bus.connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    manager.ensure_subscribed().await?;
    let unit = UnitProxy::builder(&session_bus.connection)
        .path(manager.load_unit(GRAPHICAL_TARGET).await?)?
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let changes = change_triggers(
        &session_bus.connection,
        [systemd_signal()?
            .interface("org.freedesktop.DBus.Properties")?
            .member("PropertiesChanged")?
            .arg(0, UNIT_INTERFACE)?
            .build()],
    )
    .await?;
    Ok(changes.triggered_rereads(move || {
        let unit = unit.clone();
        async move {
            Ok(GraphicalSessionTarget {
                state: unit.active_state().await?,
                reached_at: realtime_usec_timestamp(unit.active_enter_timestamp().await?),
            })
        }
    }))
}
