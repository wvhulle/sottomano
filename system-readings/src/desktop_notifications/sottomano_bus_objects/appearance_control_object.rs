use std::sync::Arc;

use sottomano_ctl::appearance_control::{AutoSwitchState, ColorScheme};
use tokio::sync::{OnceCell, mpsc};
use zbus::{Connection, fdo, fdo::DBusProxy, message::Header};

use crate::{
    desktop_notifications::{
        appearance_requests::{
            AppearanceRequest, AppearanceStatus, NextSchemeSwitch, SchemeReading,
        },
        freedesktop_notification_server::sender_process,
    },
    login_session_presence::sender_login_origin::{LoginSessionLookup, SenderLoginOrigin},
};

pub(crate) struct AppearanceControlObject {
    pub(crate) requests: mpsc::Sender<AppearanceRequest>,
    pub(crate) bus_proxy: Arc<OnceCell<DBusProxy<'static>>>,
    pub(crate) login_sessions: Arc<LoginSessionLookup>,
    pub(crate) status: AppearanceStatus,
}

impl AppearanceControlObject {
    async fn deliver_from_local_login(
        &self,
        connection: &Connection,
        header: &Header<'_>,
        request: AppearanceRequest,
    ) -> fdo::Result<()> {
        let requester = sender_process(&self.bus_proxy, connection, header).await;
        if self.login_sessions.sender_login_origin(requester).await
            == SenderLoginOrigin::RemoteLogin
        {
            return Err(fdo::Error::AccessDenied(
                "the color scheme is set from the desk, not from a remote login".to_owned(),
            ));
        }
        self.requests
            .send(request)
            .await
            .map_err(|closed| fdo::Error::Failed(closed.to_string()))
    }
}

#[zbus::interface(name = "work.sottomano.Appearance1")]
impl AppearanceControlObject {
    async fn set_scheme(
        &self,
        scheme: ColorScheme,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<()> {
        self.deliver_from_local_login(connection, &header, AppearanceRequest::SetScheme(scheme))
            .await
    }

    async fn toggle_scheme(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<()> {
        self.deliver_from_local_login(connection, &header, AppearanceRequest::ToggleScheme)
            .await
    }

    async fn set_auto_switch(
        &self,
        state: AutoSwitchState,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<()> {
        self.deliver_from_local_login(connection, &header, AppearanceRequest::AutoSwitch(state))
            .await
    }

    #[zbus(property)]
    fn scheme(&self) -> String {
        match self.status.scheme {
            SchemeReading::Unread => String::new(),
            SchemeReading::Read(scheme) => scheme.wire_name().to_owned(),
        }
    }

    #[zbus(property)]
    fn auto_switch(&self) -> String {
        self.status.auto_switch.wire_name().to_owned()
    }

    #[zbus(property)]
    fn next_switch_at(&self) -> String {
        match self.status.next_switch {
            NextSchemeSwitch::Unscheduled => String::new(),
            NextSchemeSwitch::At(switch_at) => switch_at.to_rfc3339(),
        }
    }
}
