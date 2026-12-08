use std::collections::{BTreeMap, BTreeSet};

use iced::Task;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::AlertWatch,
    menu_handles::menu_pins::GroupMenuPin,
};
use sottomano_system_readings::sqlite_state_store::StoreError;

use super::{sqlite_alert_watches, sqlite_panel_pins, sqlite_panel_pins::StoredNodeKey};
use crate::group_indicators::node_tree::{PinState, WatchSetting};

#[derive(Debug, Clone, Default)]
pub struct StoredNodeStates {
    pub pins: BTreeSet<StoredNodeKey>,
    pub watches: BTreeMap<StoredNodeKey, AlertWatch>,
}

impl StoredNodeStates {
    pub async fn load() -> Self {
        Self {
            pins: sqlite_panel_pins::load().await,
            watches: sqlite_alert_watches::load().await,
        }
    }

    #[must_use]
    pub fn pin(&self, target: &GroupMenuPin) -> PinState {
        if self.pins.contains(&StoredNodeKey::from(target)) {
            PinState::Pinned
        } else {
            PinState::Unpinned
        }
    }

    #[must_use]
    pub fn watch(&self, target: &GroupMenuPin) -> WatchSetting {
        self.watches
            .get(&StoredNodeKey::from(target))
            .map_or(WatchSetting::Unset, |watch| WatchSetting::Set(*watch))
    }
}

pub enum NodeStateSave {
    Pin {
        target: StoredNodeKey,
        pin: PinState,
    },
    Watch {
        target: StoredNodeKey,
        setting: WatchSetting,
    },
}

impl NodeStateSave {
    #[must_use]
    pub fn pin(target: &GroupMenuPin, pin: PinState) -> Self {
        NodeStateSave::Pin {
            target: StoredNodeKey::from(target),
            pin,
        }
    }

    #[must_use]
    pub fn watch(target: &GroupMenuPin, setting: WatchSetting) -> Self {
        NodeStateSave::Watch {
            target: StoredNodeKey::from(target),
            setting,
        }
    }

    async fn written(self) -> Result<(), StoreError> {
        match self {
            NodeStateSave::Pin { target, pin } => sqlite_panel_pins::save(target, pin).await,
            NodeStateSave::Watch { target, setting } => {
                sqlite_alert_watches::save(target, setting).await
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
