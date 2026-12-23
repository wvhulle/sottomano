use std::{env, future::ready};

use futures::{Stream, StreamExt, TryFutureExt, stream};
use zbus_systemd::systemd1::{ManagerProxy, UnitProxy};

use crate::{
    ReadCadence, ReadOnceSource, Source,
    non_empty_text::non_empty,
    source_loops::{ChangeTriggerStreams, read_once_loop},
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
    systemd_units_journal::{SystemdTimestamp, ensure_subscribed, realtime_usec_timestamp},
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

#[derive(Debug, Clone, Hash)]
pub struct GraphicalSessionSource;

impl Source for GraphicalSessionSource {
    type Value = GraphicalSession;
    type SourceError = BusReadError;

    const NAME: &'static str = "Where apps connect to it";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        read_once_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::ReadOnce
    }
}

impl ReadOnceSource for GraphicalSessionSource {
    fn read_once(
        &self,
    ) -> impl Future<Output = Result<GraphicalSession, Self::SourceError>> + Send {
        ready(GraphicalSession::read())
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
            tracing::warn!(%variable_name, error = %unicode_failure, "graphical session");
            None
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct GraphicalSessionTargetSource {
    pub session_bus: SessionBus,
}

impl Source for GraphicalSessionTargetSource {
    type Value = GraphicalSessionTarget;
    type SourceError = BusReadError;

    const NAME: &'static str = "Desktop startup progress";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<GraphicalSessionTarget, Self::SourceError>> + Send + 'static
    {
        let session_bus = self.session_bus;
        target_changes(session_bus).try_flatten_stream().fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

async fn target_changes(
    session_bus: SessionBus,
) -> Result<impl Stream<Item = Result<GraphicalSessionTarget, BusReadError>> + Send, BusReadError> {
    let manager = ManagerProxy::new(&session_bus.connection).await?;
    ensure_subscribed(&manager).await?;
    let unit = UnitProxy::builder(&session_bus.connection)
        .path(manager.load_unit(GRAPHICAL_TARGET.to_owned()).await?)
        .build()
        .await?;
    let changes = stream::select(
        unit.receive_active_state_changed().await.map(drop),
        unit.receive_active_enter_timestamp_changed()
            .await
            .map(drop),
    )
    .map(Ok::<_, BusReadError>);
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
