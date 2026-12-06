use iced::Task;

use super::{
    SessionPowerMenu,
    session_power_group::{SessionMessage, SessionPowerGroup},
};
use crate::group_indicators::node_tree::NodeAction;

#[derive(Debug, Clone)]
pub enum SessionPowerMenuMessage {
    SessionPower(SessionMessage),
}

impl SessionPowerMenu {
    pub fn update(
        &mut self,
        message: SessionPowerMenuMessage,
    ) -> NodeAction<SessionPowerMenuMessage> {
        match message {
            SessionPowerMenuMessage::SessionPower(message) => self
                .session_power_group
                .update(message)
                .map(SessionPowerMenuMessage::SessionPower),
        }
    }

    pub fn load(&self) -> Task<SessionPowerMenuMessage> {
        SessionPowerGroup::load().map(SessionPowerMenuMessage::SessionPower)
    }
}
