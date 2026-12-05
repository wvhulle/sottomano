use iced::Task;

use super::{
    SessionPowerMenu,
    session_power_group::{SessionMessage, SessionPowerGroup},
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::MenuUpdate,
    },
};

#[derive(Debug)]
pub enum SessionPowerMenuMessage {
    SessionPower(SessionMessage),
}

#[derive(Debug, Clone)]
pub enum SessionPowerMenuInteraction {
    SessionPower(SessionMessage),
}

impl SessionPowerMenu {
    pub fn update(
        &mut self,
        message: SessionPowerMenuMessage,
    ) -> MenuUpdate<SessionPowerMenuMessage> {
        match message {
            SessionPowerMenuMessage::SessionPower(delivery) => {
                MenuUpdate::from(self.session_power_group.update(delivery))
                    .map(SessionPowerMenuMessage::SessionPower)
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: SessionPowerMenuInteraction,
    ) -> MenuUpdate<SessionPowerMenuMessage> {
        match interaction {
            SessionPowerMenuInteraction::SessionPower(interaction) => {
                MenuUpdate::from(self.session_power_group.update(interaction))
                    .map(SessionPowerMenuMessage::SessionPower)
            }
        }
    }

    pub fn load(&self) -> Task<SessionPowerMenuMessage> {
        Task::batch([SessionPowerGroup::load().map(SessionPowerMenuMessage::SessionPower)])
    }
}

impl From<SessionPowerMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: SessionPowerMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::SessionPower(interaction))
    }
}

impl From<SessionMessage> for IndicatorGroupInteraction {
    fn from(interaction: SessionMessage) -> Self {
        IndicatorGroupInteraction::from(SessionPowerMenuInteraction::SessionPower(interaction))
    }
}

impl From<SessionMessage> for PanelMenusMessage {
    fn from(message: SessionMessage) -> Self {
        PanelMenusMessage::SessionPower(SessionPowerMenuMessage::SessionPower(message))
    }
}
