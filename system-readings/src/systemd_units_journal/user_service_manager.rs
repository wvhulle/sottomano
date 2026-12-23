use futures::{Stream, StreamExt, TryFutureExt, stream};
use zbus_systemd::systemd1::ManagerProxy;

use crate::{
    ReadCadence, Source,
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::{
        dbus_change_signals::change_triggers,
        dbus_desktop_buses::{BusReadError, SessionBus},
    },
    systemd_units_journal::{
        SystemdTimestamp, UNIT_INTERFACE, ensure_subscribed, realtime_usec_timestamp,
        systemd_signal,
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserServiceManager {
    pub version: String,
    pub state: String,
    pub started_at: SystemdTimestamp,
}

#[derive(Debug, Clone, Hash)]
pub struct UserServiceManagerSource {
    pub session_bus: SessionBus,
}

impl Source for UserServiceManagerSource {
    type Value = UserServiceManager;
    type SourceError = BusReadError;

    const NAME: &'static str = "Your systemd instance right now";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<UserServiceManager, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        manager_state_changes(session_bus)
            .try_flatten_stream()
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

async fn manager_state_changes(
    session_bus: SessionBus,
) -> Result<impl Stream<Item = Result<UserServiceManager, BusReadError>> + Send, BusReadError> {
    let manager = ManagerProxy::new(&session_bus.connection).await?;
    ensure_subscribed(&manager).await?;
    let launched = UserServiceManager {
        version: manager.version().await?,
        state: manager.system_state().await?,
        started_at: realtime_usec_timestamp(manager.userspace_timestamp().await?),
    };
    let state_triggers = change_triggers(
        &session_bus.connection,
        [systemd_signal()
            .interface("org.freedesktop.DBus.Properties")
            .member("PropertiesChanged")
            .arg(0, UNIT_INTERFACE)
            .build()?],
    )
    .await?;
    let state_triggers = stream::select_all([
        state_triggers.boxed(),
        manager
            .receive_startup_finished()
            .await?
            .map(|_| Ok(()))
            .boxed(),
        manager.receive_job_removed().await?.map(|_| Ok(())).boxed(),
    ]);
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
