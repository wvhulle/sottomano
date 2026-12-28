use std::collections::{HashMap, HashSet};

use iced::Task;
use sottomano_surfaces::{
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    menu_handles::menu_pins::GroupMenuPin,
};
use sottomano_system_readings::sqlite_state_store::StoreError;

use super::{sqlite_alert_watches, sqlite_panel_pins};
use crate::group_indicators::node_tree::{PinState, WatchSetting};

#[derive(Debug, Clone, Default)]
pub struct StoredNodeStates {
    pub pins: HashSet<GroupMenuPin>,
    pub watches: HashMap<GroupMenuPin, AlertWatch>,
}

impl StoredNodeStates {
    pub async fn load() -> Self {
        Self {
            pins: sqlite_panel_pins::load().await,
            watches: sqlite_alert_watches::load().await,
        }
    }

    #[must_use]
    pub fn pin(&self, node: &GroupMenuPin) -> PinState {
        if self.pins.contains(&node.remembered()) {
            PinState::Pinned
        } else {
            PinState::Unpinned
        }
    }

    #[must_use]
    pub fn watch(&self, node: &GroupMenuPin) -> WatchSetting {
        self.watches
            .get(&node.remembered())
            .map_or(WatchSetting::Unset, |watch| WatchSetting::Set(*watch))
    }
}

pub enum NodeStateSave {
    Pin {
        node: GroupMenuPin,
        pin: PinState,
    },
    Watch {
        node: GroupMenuPin,
        setting: WatchSetting,
    },
}

impl NodeStateSave {
    async fn written(self) -> Result<(), StoreError> {
        match self {
            NodeStateSave::Pin { node, pin } => sqlite_panel_pins::save(node, pin).await,
            NodeStateSave::Watch { node, setting } => {
                sqlite_alert_watches::save(node, setting).await
            }
        }
    }
}

pub fn persisted<Message: Send + 'static>(save: NodeStateSave) -> Task<Message> {
    Task::future(async move {
        if let Err(store_error) = save.written().await {
            tracing::warn!(error = %store_error, "panel node state was not saved");
        }
    })
    .discard()
}
