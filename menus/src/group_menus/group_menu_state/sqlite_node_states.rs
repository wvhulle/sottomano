use std::collections::{BTreeMap, BTreeSet};

use iced::Task;
use sottomano_surfaces::{
    hover_cards::{IndicatorKey, hover_card_body::hover_card_source_delivery::AlertWatch},
    indicator_group_identity::IndicatorGroupIdentity,
};
use sottomano_system_readings::sqlite_state_store::StoreError;

use super::{
    GroupMenuPin, sqlite_alert_watches,
    sqlite_alert_watches::WatchChange,
    sqlite_panel_pins,
    sqlite_panel_pins::{PinChange, StoredGroupMenuPin},
    stored_menu_pin,
};
use crate::group_indicators::node_tree::{PinState, WatchSetting};

#[derive(Debug, Clone, Default)]
pub struct StoredNodeStates {
    pub pins: BTreeSet<StoredGroupMenuPin>,
    pub watches: BTreeMap<StoredGroupMenuPin, AlertWatch>,
}

impl StoredNodeStates {
    pub async fn load() -> Self {
        Self {
            pins: sqlite_panel_pins::load().await,
            watches: sqlite_alert_watches::load().await,
        }
    }

    fn stored_pin(&self, target: &StoredGroupMenuPin) -> PinState {
        if self.pins.contains(target) {
            PinState::Pinned
        } else {
            PinState::Unpinned
        }
    }

    fn stored_watch(&self, target: &StoredGroupMenuPin) -> WatchSetting {
        self.watches
            .get(target)
            .map_or(WatchSetting::Unset, |watch| WatchSetting::Set(*watch))
    }

    #[must_use]
    pub fn row_pin(&self, key: &IndicatorKey) -> PinState {
        self.stored_pin(&stored_menu_pin(GroupMenuPin::Item(key.clone())))
    }

    #[must_use]
    pub fn row_watch(&self, key: &IndicatorKey) -> WatchSetting {
        self.stored_watch(&stored_menu_pin(GroupMenuPin::Item(key.clone())))
    }

    #[must_use]
    pub fn group_pin(&self, identity: &IndicatorGroupIdentity) -> PinState {
        self.stored_pin(&stored_menu_pin(GroupMenuPin::Group(identity.clone())))
    }

    #[must_use]
    pub fn group_watch(&self, identity: &IndicatorGroupIdentity) -> WatchSetting {
        self.stored_watch(&stored_menu_pin(GroupMenuPin::Group(identity.clone())))
    }
}

pub enum NodeStateSave {
    Pin {
        target: StoredGroupMenuPin,
        change: PinChange,
    },
    Watch {
        target: StoredGroupMenuPin,
        change: WatchChange,
    },
}

fn pin_change(pin: PinState) -> PinChange {
    match pin {
        PinState::Pinned => PinChange::Pin,
        PinState::Unpinned => PinChange::Unpin,
    }
}

impl NodeStateSave {
    #[must_use]
    pub fn row_pin(key: IndicatorKey, pin: PinState) -> Self {
        NodeStateSave::Pin {
            target: stored_menu_pin(GroupMenuPin::Item(key)),
            change: pin_change(pin),
        }
    }

    #[must_use]
    pub fn group_pin(identity: IndicatorGroupIdentity, pin: PinState) -> Self {
        NodeStateSave::Pin {
            target: stored_menu_pin(GroupMenuPin::Group(identity)),
            change: pin_change(pin),
        }
    }

    #[must_use]
    pub fn row_watch(key: IndicatorKey, watch: AlertWatch) -> Self {
        NodeStateSave::Watch {
            target: stored_menu_pin(GroupMenuPin::Item(key)),
            change: WatchChange::Set(watch),
        }
    }

    #[must_use]
    pub fn group_watch(identity: IndicatorGroupIdentity, watch: AlertWatch) -> Self {
        NodeStateSave::Watch {
            target: stored_menu_pin(GroupMenuPin::Group(identity)),
            change: WatchChange::Set(watch),
        }
    }

    #[must_use]
    pub fn cleared_watch(key: IndicatorKey) -> Self {
        NodeStateSave::Watch {
            target: stored_menu_pin(GroupMenuPin::Item(key)),
            change: WatchChange::Cleared,
        }
    }

    async fn written(self) -> Result<(), StoreError> {
        match self {
            NodeStateSave::Pin { target, change } => sqlite_panel_pins::save(target, change).await,
            NodeStateSave::Watch { target, change } => {
                sqlite_alert_watches::save(target, change).await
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
