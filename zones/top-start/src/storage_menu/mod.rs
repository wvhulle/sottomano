use std::{
    collections::{BTreeMap, btree_map::Entry},
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, MenuGroup, NodeAction, NodeStateMessage, RestoredStates,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    menu_handles::{group_menu_topic::GroupMenuTopic, menu_group_keys::StorageGroupKey},
};
use sottomano_system_readings::{
    disk_storage::block_filesystem_mounts::BlockFilesystemDiscoverySource,
    portable_media_devices::PortableMediaDevicesSource,
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};
use sottomano_toml_config::Config;

use self::{
    menu_routing::StorageMenuMessage,
    undiscovered_storage_group::{UndiscoveredStorage, UndiscoveredStorageGroup},
};

pub mod menu_routing;
mod mount_discovery;
pub mod mtp_device_group;
pub mod physical_drive_group;
pub mod storage_space_group;
pub mod undiscovered_storage_group;

pub struct StorageMenu {
    pub session_bus: BusLink<SessionBus>,
    pub block_discovery: LatestSourceValue<BlockFilesystemDiscoverySource>,
    pub portable_devices: LatestSourceValue<PortableMediaDevicesSource>,
    pub stored: RestoredStates,
    pub groups: BTreeMap<StorageGroupKey, Box<dyn MenuGroup<StorageMenu>>>,
}

#[derive(Clone, Copy)]
pub struct StorageInput<'menu> {
    pub block_discovery: &'menu LatestSourceValue<BlockFilesystemDiscoverySource>,
    pub portable_devices: &'menu LatestSourceValue<PortableMediaDevicesSource>,
}

impl Default for StorageMenu {
    fn default() -> Self {
        let groups: [(StorageGroupKey, Box<dyn MenuGroup<StorageMenu>>); 2] = [
            (
                StorageGroupKey::FilesystemDiscovery,
                Box::new(UndiscoveredStorageGroup::from(
                    UndiscoveredStorage::Filesystems,
                )),
            ),
            (
                StorageGroupKey::DriveDiscovery,
                Box::new(UndiscoveredStorageGroup::from(UndiscoveredStorage::Drives)),
            ),
        ];
        Self {
            session_bus: BusLink::Connecting,
            block_discovery: LatestSourceValue::default(),
            portable_devices: LatestSourceValue::default(),
            stored: RestoredStates::Unrestored,
            groups: BTreeMap::from(groups),
        }
    }
}

impl Index<StorageGroupKey> for StorageMenu {
    type Output = dyn MenuGroup<StorageMenu>;

    fn index(&self, key: StorageGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for StorageMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(GroupMenuTopic::Storage.title())
    }
}

impl PanelNode for StorageMenu {
    type ChildKey = StorageGroupKey;
    type Child = dyn MenuGroup<StorageMenu>;
    type ChildMessage = StorageMenuMessage;
    type ChildInput<'parent> = StorageInput<'parent>;
    type Message = StorageMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = StorageGroupKey> {
        self.groups.keys().cloned()
    }
}

impl StorageMenu {
    #[must_use]
    pub fn input(&self) -> StorageInput<'_> {
        StorageInput {
            block_discovery: &self.block_discovery,
            portable_devices: &self.portable_devices,
        }
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        match self.group_card(key, self.input(), config, clock) {
            CardOffer::Card(card) => Some(card),
            CardOffer::NoCard => None,
        }
    }

    fn settle_undiscovered(
        groups: &mut BTreeMap<StorageGroupKey, Box<dyn MenuGroup<StorageMenu>>>,
        key: StorageGroupKey,
        storage: UndiscoveredStorage,
        discovered_count: usize,
    ) -> Vec<StorageGroupKey> {
        if discovered_count > 0 {
            groups.remove(&key);
            return Vec::new();
        }
        match groups.entry(key.clone()) {
            Entry::Occupied(_) => Vec::new(),
            Entry::Vacant(vacant) => {
                vacant.insert(Box::new(UndiscoveredStorageGroup::from(storage)));
                vec![key]
            }
        }
    }

    fn renew_groups(
        &mut self,
        fresh_keys: &[StorageGroupKey],
        config: &Config,
        clock: Clock,
    ) -> NodeAction<StorageMenuMessage> {
        let input = StorageInput {
            block_discovery: &self.block_discovery,
            portable_devices: &self.portable_devices,
        };
        let stored = &self.stored;
        Self::change_groups(
            &mut self.groups,
            |_key| true,
            |key, group| {
                let renewed = group.menu_reading_changed(key.clone(), input, config, clock);
                let restored = match stored {
                    RestoredStates::Restored(stored) if fresh_keys.contains(&key) => group
                        .state_changed(
                            key,
                            NodeStateMessage::Restore(stored.clone()),
                            input,
                            config,
                            clock,
                        ),
                    RestoredStates::Restored(_) | RestoredStates::Unrestored => NodeAction::None,
                };
                NodeAction::Batch(vec![renewed, restored])
            },
        )
    }
}
