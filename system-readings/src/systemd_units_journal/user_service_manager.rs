use futures::Stream;
use zbus::proxy::CacheProperties;

use crate::{
    PushedSource, Source,
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::{
        dbus_change_signals::change_triggers,
        dbus_desktop_buses::{BusReadError, SessionBus},
        peer_subscription::subscribed,
    },
    systemd_units_journal::{
        ManagerProxy, SystemdTimestamp, UNIT_INTERFACE, manager_signal, realtime_usec_timestamp,
        systemd_signal,
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserServiceManager {
    pub version: String,
    pub state: String,
    pub started_at: SystemdTimestamp,
}

impl Source for UserServiceManager {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Your systemd instance right now";
}

impl PushedSource for UserServiceManager {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        subscribed(session_bus, manager_state_changes)
    }
}

async fn manager_state_changes(
    session_bus: SessionBus,
) -> Result<impl Stream<Item = Result<UserServiceManager, BusReadError>> + Send, BusReadError> {
    let manager = ManagerProxy::builder(&session_bus.connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    manager.ensure_subscribed().await?;
    let launched = UserServiceManager {
        version: manager.version().await?,
        state: manager.system_state().await?,
        started_at: realtime_usec_timestamp(manager.userspace_timestamp().await?),
    };
    let state_triggers = change_triggers(
        &session_bus.connection,
        [
            manager_signal("StartupFinished")?,
            manager_signal("JobRemoved")?,
            systemd_signal()?
                .interface("org.freedesktop.DBus.Properties")?
                .member("PropertiesChanged")?
                .arg(0, UNIT_INTERFACE)?
                .build(),
        ],
    )
    .await?;
    Ok(state_triggers.triggered_rereads(move || {
        let manager = manager.clone();
        let launched = launched.clone();
        async move {
            Ok(UserServiceManager {
                state: manager.system_state().await?,
                ..launched
            })
        }
    }))
}
