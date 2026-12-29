use std::sync::Arc;

use chrono::{Local, TimeZone};
use sottomano_bus_contract::{
    bus_contract::ControlCallRefusal,
    notification_quiet_mode::{QuietControlSource, QuietState, UNBOUNDED_END},
};
use tokio::sync::{OnceCell, mpsc};
use zbus::{Connection, fdo::DBusProxy, message::Header};

use crate::{
    desktop_notifications::{
        freedesktop_notification_server::sender_process,
        quiet_requests::{QuietRequest, QuietRequestEnd, QuietStatus, QuietStatusEnd},
    },
    login_session_presence::sender_login_origin::{LoginSessionLookup, SenderLoginOrigin},
};

pub(crate) struct NotificationQuietMode {
    pub(crate) requests: mpsc::Sender<QuietRequest>,
    pub(crate) bus_proxy: Arc<OnceCell<DBusProxy<'static>>>,
    pub(crate) login_sessions: Arc<LoginSessionLookup>,
    pub(crate) status: QuietStatus,
}

impl NotificationQuietMode {
    async fn deliver_from_local_login(
        &self,
        connection: &Connection,
        header: &Header<'_>,
        request: QuietRequest,
    ) -> Result<(), ControlCallRefusal> {
        let requester = sender_process(&self.bus_proxy, connection, header).await;
        if self.login_sessions.sender_login_origin(requester).await
            == SenderLoginOrigin::RemoteLogin
        {
            return Err(ControlCallRefusal::CallerOnRemoteLogin);
        }
        self.requests
            .send(request)
            .await
            .map_err(|_| ControlCallRefusal::ShellStopped)
    }
}

#[zbus::interface(name = "work.sottomano.NotificationQuietMode1")]
impl NotificationQuietMode {
    async fn set_until_schedule_edge(
        &self,
        state: QuietState,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), ControlCallRefusal> {
        let request = QuietRequest::Set {
            state,
            end: QuietRequestEnd::NextScheduleEdge,
        };
        self.deliver_from_local_login(connection, &header, request)
            .await
    }

    async fn set_until(
        &self,
        state: QuietState,
        until_unix_seconds: i64,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), ControlCallRefusal> {
        let Some(until) = Local.timestamp_opt(until_unix_seconds, 0).single() else {
            return Err(ControlCallRefusal::QuietEndNotLocalTime);
        };
        let request = QuietRequest::Set {
            state,
            end: QuietRequestEnd::At(until),
        };
        self.deliver_from_local_login(connection, &header, request)
            .await
    }

    async fn follow_schedule(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), ControlCallRefusal> {
        self.deliver_from_local_login(connection, &header, QuietRequest::FollowSchedule)
            .await
    }

    async fn hold(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), ControlCallRefusal> {
        let Some(holder) = header.sender() else {
            return Err(ControlCallRefusal::CallerHasNoBusName);
        };
        let request = QuietRequest::Hold {
            holder: holder.to_string(),
        };
        self.deliver_from_local_login(connection, &header, request)
            .await
    }

    #[zbus(property)]
    fn quiet_state(&self) -> QuietState {
        self.status.state
    }

    #[zbus(property)]
    fn control_source(&self) -> QuietControlSource {
        self.status.control
    }

    #[zbus(property)]
    fn ends_at_unix_seconds(&self) -> i64 {
        match self.status.end {
            QuietStatusEnd::Unbounded => UNBOUNDED_END,
            QuietStatusEnd::At(ends_at) => ends_at.timestamp(),
        }
    }
}
