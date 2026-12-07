use super::{SessionPowerMenu, session_power_group::SessionMessage};
use crate::group_indicators::node_tree::{NodeAction, NodeStateMessage};

#[derive(Debug, Clone)]
pub enum SessionPowerMenuMessage {
    SessionPower(SessionMessage),
    Shared(NodeStateMessage),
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
            SessionPowerMenuMessage::Shared(shared) => self
                .session_power_group
                .update(SessionMessage::State(shared))
                .map(SessionPowerMenuMessage::SessionPower),
        }
    }
}
