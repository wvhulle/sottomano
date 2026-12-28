use std::sync::Arc;

use super::NodeStateMessage;
use crate::group_menus::group_menu_state::StoredNodeStates;

#[derive(Debug, Clone, Default)]
pub enum RestoredStates {
    #[default]
    Unrestored,
    Restored(Arc<StoredNodeStates>),
}

impl RestoredStates {
    pub fn update(&mut self, message: &NodeStateMessage) {
        if let NodeStateMessage::Restore(stored) = message {
            *self = RestoredStates::Restored(Arc::clone(stored));
        }
    }
}
