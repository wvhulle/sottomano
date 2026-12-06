use std::sync::Arc;

use super::{GroupSetting, IndicatorState, NodeStateMessage};
use crate::group_menus::group_menu_state::StoredNodeStates;

#[derive(Debug, Clone, Default)]
pub enum RestoredStates {
    #[default]
    Unrestored,
    Restored(Arc<StoredNodeStates>),
}

impl RestoredStates {
    pub fn prepare(&self, state: &mut IndicatorState, inherited: &GroupSetting) {
        state.inherited = inherited.clone();
        if let RestoredStates::Restored(stored) = self {
            state.restore_from(stored);
        }
    }

    pub fn update(&mut self, message: &NodeStateMessage) {
        if let NodeStateMessage::Restore(stored) = message {
            *self = RestoredStates::Restored(Arc::clone(stored));
        }
    }
}
