use std::collections::{BTreeMap, BTreeSet};

use iced::Task;
use sottomano_surfaces::{
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    menu_handles::menu_pins::GroupMenuPin, node_paths::group_paths::GroupPath,
};
use sottomano_system_readings::sqlite_state_store::StoreError;

use super::{
    sqlite_alert_watches, sqlite_panel_pins,
    sqlite_panel_pins::{StoredIndicatorName, StoredNodeKey},
};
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
    pub fn in_group(&self, group: &GroupPath) -> StoredGroupStates {
        let whole_group = StoredNodeKey::from(&GroupMenuPin::Group(group.clone()));
        let row_name = |stored: &StoredNodeKey| match &stored.indicator_name {
            StoredIndicatorName::Indicator(row_name)
                if stored.group_family == whole_group.group_family
                    && stored.group_instance == whole_group.group_instance =>
            {
                Some(row_name.clone())
            }
            StoredIndicatorName::Indicator(_) | StoredIndicatorName::WholeGroup => None,
        };
        StoredGroupStates {
            pin: if self.pins.contains(&whole_group) {
                PinState::Pinned
            } else {
                PinState::Unpinned
            },
            watch: self
                .watches
                .get(&whole_group)
                .map_or(WatchSetting::Unset, |watch| WatchSetting::Set(*watch)),
            rows: StoredRowStates {
                pins: self.pins.iter().filter_map(row_name).collect(),
                watches: self
                    .watches
                    .iter()
                    .filter_map(|(stored, watch)| Some((row_name(stored)?, *watch)))
                    .collect(),
            },
        }
    }
}

pub struct StoredGroupStates {
    pub pin: PinState,
    pub watch: WatchSetting,
    pub rows: StoredRowStates,
}

#[derive(Debug, Clone, Default)]
pub struct StoredRowStates {
    pins: BTreeSet<String>,
    watches: BTreeMap<String, AlertWatch>,
}

impl StoredRowStates {
    #[must_use]
    pub fn pin(&self, row_name: &str) -> PinState {
        if self.pins.contains(row_name) {
            PinState::Pinned
        } else {
            PinState::Unpinned
        }
    }

    #[must_use]
    pub fn watch(&self, row_name: &str) -> WatchSetting {
        self.watches
            .get(row_name)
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
