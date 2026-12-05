use iced::{Subscription, Task};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBuses;
use sottomano_toml_config::Config;

use super::{
    SessionMenu,
    idle_pause_groups::{IdlePauseGroups, IdlePauseInteraction, IdlePauseMessage},
    login_session_group::{
        LoginSessionBusRequest, LoginSessionGroup, LoginSessionInteraction, LoginSessionMessage,
    },
    tray_group::{TrayGroup, TrayMessage},
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::MenuUpdate,
    },
};

#[derive(Debug)]
pub enum SessionMenuMessage {
    IdlePause(IdlePauseMessage),
    LoginSession(LoginSessionMessage),
    Tray(TrayMessage),
}

#[derive(Debug, Clone)]
pub enum SessionMenuInteraction {
    IdlePause(IdlePauseInteraction),
    LoginSession(LoginSessionInteraction),
    Tray(TrayMessage),
}

impl SessionMenu {
    pub fn update(
        &mut self,
        message: SessionMenuMessage,
        clock: Clock,
    ) -> MenuUpdate<SessionMenuMessage> {
        match message {
            SessionMenuMessage::IdlePause(delivery) => {
                MenuUpdate::from(self.idle_pause_groups.update(delivery, clock))
                    .map(SessionMenuMessage::IdlePause)
            }
            SessionMenuMessage::LoginSession(delivery) => {
                MenuUpdate::from(self.login_session_group.update(delivery, clock))
                    .map(SessionMenuMessage::LoginSession)
            }
            SessionMenuMessage::Tray(delivery) => {
                MenuUpdate::from(self.tray_group.update(delivery, clock))
                    .map(SessionMenuMessage::Tray)
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: SessionMenuInteraction,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<SessionMenuMessage> {
        match interaction {
            SessionMenuInteraction::IdlePause(interaction) => {
                MenuUpdate::from(self.idle_pause_groups.interact(interaction))
                    .map(SessionMenuMessage::IdlePause)
            }
            SessionMenuInteraction::LoginSession(interaction) => MenuUpdate::from(
                self.login_session_group
                    .interact(interaction, config, clock),
            )
            .map(SessionMenuMessage::LoginSession),
            SessionMenuInteraction::Tray(interaction) => {
                self.update(SessionMenuMessage::Tray(interaction), clock)
            }
        }
    }

    pub fn load(&self) -> Task<SessionMenuMessage> {
        Task::batch([IdlePauseGroups::load().map(SessionMenuMessage::IdlePause)])
    }

    pub fn subscription(&self) -> Subscription<SessionMenuMessage> {
        Subscription::batch([TrayGroup::subscription().map(SessionMenuMessage::Tray)])
    }

    pub fn bus_subscription(
        &self,
        buses: &DesktopBuses,
        config: &Config,
    ) -> Subscription<SessionMenuMessage> {
        Subscription::batch([
            LoginSessionGroup::subscription(buses).map(SessionMenuMessage::LoginSession),
            IdlePauseGroups::subscription(
                buses,
                config.panel_menus.agenda.session_focus.idle_detection_delay,
            )
            .map(SessionMenuMessage::IdlePause),
        ])
    }
}

#[derive(Debug, Clone, Copy)]
pub enum SessionMenuBusRequest {
    LoginSession(LoginSessionBusRequest),
}

impl TryFrom<SessionMenuInteraction> for SessionMenuBusRequest {
    type Error = SessionMenuInteraction;

    fn try_from(interaction: SessionMenuInteraction) -> Result<Self, Self::Error> {
        match interaction {
            SessionMenuInteraction::LoginSession(LoginSessionInteraction::OnBuses(request)) => {
                Ok(Self::LoginSession(request))
            }
            local => Err(local),
        }
    }
}

impl SessionMenu {
    pub fn on_buses(
        &mut self,
        request: SessionMenuBusRequest,
        buses: &DesktopBuses,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<SessionMenuMessage> {
        match request {
            SessionMenuBusRequest::LoginSession(request) => MenuUpdate::from(
                self.login_session_group
                    .on_buses(request, config, buses, clock),
            )
            .map(SessionMenuMessage::LoginSession),
        }
    }
}

impl From<SessionMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: SessionMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::Session(interaction))
    }
}

impl From<IdlePauseInteraction> for IndicatorGroupInteraction {
    fn from(interaction: IdlePauseInteraction) -> Self {
        IndicatorGroupInteraction::from(SessionMenuInteraction::IdlePause(interaction))
    }
}

impl From<LoginSessionInteraction> for IndicatorGroupInteraction {
    fn from(interaction: LoginSessionInteraction) -> Self {
        IndicatorGroupInteraction::from(SessionMenuInteraction::LoginSession(interaction))
    }
}

impl From<TrayMessage> for IndicatorGroupInteraction {
    fn from(interaction: TrayMessage) -> Self {
        IndicatorGroupInteraction::from(SessionMenuInteraction::Tray(interaction))
    }
}

impl From<IdlePauseMessage> for PanelMenusMessage {
    fn from(message: IdlePauseMessage) -> Self {
        PanelMenusMessage::Session(SessionMenuMessage::IdlePause(message))
    }
}

impl From<LoginSessionMessage> for PanelMenusMessage {
    fn from(message: LoginSessionMessage) -> Self {
        PanelMenusMessage::Session(SessionMenuMessage::LoginSession(message))
    }
}

impl From<TrayMessage> for PanelMenusMessage {
    fn from(message: TrayMessage) -> Self {
        PanelMenusMessage::Session(SessionMenuMessage::Tray(message))
    }
}
