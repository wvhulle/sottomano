use std::sync::Arc;

use sottomano_bus_contract::{
    bus_contract::ControlCallRefusal,
    color_scheme_switch::{AutoSwitchState, ColorScheme, ColorSchemeReading, UNSCHEDULED_SWITCH},
};
use tokio::sync::{OnceCell, mpsc};
use zbus::{Connection, fdo::DBusProxy, message::Header};

use crate::{
    desktop_notifications::{
        appearance_requests::{
            AppearanceRequest, AppearanceStatus, NextSchemeSwitch, SchemeReading,
        },
        freedesktop_notification_server::sender_process,
    },
    login_session_presence::sender_login_origin::{LoginSessionLookup, SenderLoginOrigin},
};

pub(crate) struct ColorSchemeSwitch {
    pub(crate) requests: mpsc::Sender<AppearanceRequest>,
    pub(crate) bus_proxy: Arc<OnceCell<DBusProxy<'static>>>,
    pub(crate) login_sessions: Arc<LoginSessionLookup>,
    pub(crate) status: AppearanceStatus,
}

impl ColorSchemeSwitch {
    async fn deliver_from_local_login(
        &self,
        connection: &Connection,
        header: &Header<'_>,
        request: AppearanceRequest,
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

#[zbus::interface(name = "work.sottomano.ColorSchemeSwitch1")]
impl ColorSchemeSwitch {
    async fn set_scheme(
        &self,
        scheme: ColorScheme,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), ControlCallRefusal> {
        self.deliver_from_local_login(connection, &header, AppearanceRequest::SetScheme(scheme))
            .await
    }

    async fn toggle_scheme(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), ControlCallRefusal> {
        self.deliver_from_local_login(connection, &header, AppearanceRequest::ToggleScheme)
            .await
    }

    async fn set_auto_switch(
        &self,
        state: AutoSwitchState,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> Result<(), ControlCallRefusal> {
        self.deliver_from_local_login(connection, &header, AppearanceRequest::AutoSwitch(state))
            .await
    }

    #[zbus(property)]
    fn scheme(&self) -> ColorSchemeReading {
        match self.status.scheme {
            SchemeReading::Unread => ColorSchemeReading::Unread,
            SchemeReading::Read(scheme) => ColorSchemeReading::from(scheme),
        }
    }

    #[zbus(property)]
    fn auto_switch(&self) -> AutoSwitchState {
        self.status.auto_switch
    }

    #[zbus(property)]
    fn next_switch_at_unix_seconds(&self) -> i64 {
        match self.status.next_switch {
            NextSchemeSwitch::Unscheduled => UNSCHEDULED_SWITCH,
            NextSchemeSwitch::At(switch_at) => switch_at.timestamp(),
        }
    }
}
