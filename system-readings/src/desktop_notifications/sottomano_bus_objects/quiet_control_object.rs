use std::sync::Arc;

use chrono::{Local, TimeZone};
use sottomano_ctl::quiet_control::QuietState;
use tokio::sync::{OnceCell, mpsc};
use zbus::{Connection, fdo, fdo::DBusProxy, message::Header};

use crate::{
    desktop_notifications::{
        freedesktop_notification_server::sender_process,
        quiet_requests::{QuietRequest, QuietRequestEnd, QuietStatus, QuietStatusEnd},
    },
    login_session_presence::sender_login_origin::{LoginSessionLookup, SenderLoginOrigin},
};

pub(crate) struct QuietControlObject {
    pub(crate) requests: mpsc::Sender<QuietRequest>,
    pub(crate) bus_proxy: Arc<OnceCell<DBusProxy<'static>>>,
    pub(crate) login_sessions: Arc<LoginSessionLookup>,
    pub(crate) status: QuietStatus,
}

impl QuietControlObject {
    async fn deliver_from_local_login(
        &self,
        connection: &Connection,
        header: &Header<'_>,
        request: QuietRequest,
    ) -> fdo::Result<()> {
        let requester = sender_process(&self.bus_proxy, connection, header).await;
        if self.login_sessions.sender_login_origin(requester).await
            == SenderLoginOrigin::RemoteLogin
        {
            return Err(fdo::Error::AccessDenied(
                "quiet mode is set from the desk, not from a remote login".to_owned(),
            ));
        }
        self.requests
            .send(request)
            .await
            .map_err(|closed| fdo::Error::Failed(closed.to_string()))
    }
}

#[zbus::interface(name = "work.sottomano.Quiet1")]
impl QuietControlObject {
    async fn set_until_schedule_edge(
        &self,
        state: QuietState,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<()> {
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
    ) -> fdo::Result<()> {
        let Some(until) = Local.timestamp_opt(until_unix_seconds, 0).single() else {
            return Err(fdo::Error::InvalidArgs(format!(
                "{until_unix_seconds} is not a local time"
            )));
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
    ) -> fdo::Result<()> {
        self.deliver_from_local_login(connection, &header, QuietRequest::FollowSchedule)
            .await
    }

    async fn hold(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<()> {
        let Some(holder) = header.sender() else {
            return Err(fdo::Error::AccessDenied(
                "a hold needs a caller on the bus".to_owned(),
            ));
        };
        let request = QuietRequest::Hold {
            holder: holder.to_string(),
        };
        self.deliver_from_local_login(connection, &header, request)
            .await
    }

    #[zbus(property)]
    fn state(&self) -> String {
        self.status.state.wire_name().to_owned()
    }

    #[zbus(property)]
    fn control(&self) -> String {
        self.status.control.wire_name().to_owned()
    }

    #[zbus(property)]
    fn ends_at(&self) -> String {
        match self.status.end {
            QuietStatusEnd::Unbounded => String::new(),
            QuietStatusEnd::At(ends_at) => ends_at.to_rfc3339(),
        }
    }
}
