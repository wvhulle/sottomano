use std::{env, future::ready};

use futures::Stream;
use zbus::proxy::CacheProperties;

use crate::{
    PushedSource, ReadOnceSource, Source,
    non_empty_text::non_empty,
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::{
        dbus_change_signals::change_triggers,
        dbus_desktop_buses::{BusReadError, SessionBus},
        peer_subscription::subscribed,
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

impl Source for GraphicalSession {
    type SourceError = BusReadError;
    type SourceInputs = ();

    const NAME: &'static str = "Where apps connect to it";
}

impl ReadOnceSource for GraphicalSession {
    fn read_once(
        (): &Self::SourceInputs,
    ) -> impl Future<Output = Result<Self, Self::SourceError>> + Send {
        ready(Self::read())
    }
}

impl GraphicalSession {
    fn read() -> Result<Self, BusReadError> {
        Ok(Self {
            current_desktop: session_environment_variable("XDG_CURRENT_DESKTOP")
                .map_or(DesktopName::Unnamed, DesktopName::Named),
            session_desktop: session_environment_variable("XDG_SESSION_DESKTOP")
                .map_or(DesktopName::Unnamed, DesktopName::Named),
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

impl Source for GraphicalSessionTarget {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Desktop startup progress";
}

impl PushedSource for GraphicalSessionTarget {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        subscribed(session_bus, target_changes)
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
