use std::collections::BTreeMap;

use sottomano_panel_nodes::group_indicators::node_tree::{KeyedGroupMessage, MenuGroup};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    menu_handles::menu_group_keys::StorageGroupKey,
};

pub use self::mounted_filesystem_group::{FilesystemCard, FilesystemMessage};
use super::{
    StorageMenu, menu_routing::StorageMenuMessage, undiscovered_storage_group::UndiscoveredStorage,
};

mod filesystem_properties;
mod filesystem_usage;
mod mounted_filesystem_group;
mod snapshot_deletion;
mod subvolume_usage;

const BCACHEFS_FS_TYPE: &str = "bcachefs";
const SUBVOLUME_USAGE_GLYPH: Phosphor = Phosphor::FolderSimple(Weight::Regular);

impl From<KeyedGroupMessage<StorageGroupKey, FilesystemMessage>> for StorageMenuMessage {
    fn from(keyed: KeyedGroupMessage<StorageGroupKey, FilesystemMessage>) -> Self {
        let StorageGroupKey::Filesystem(mount_point) = keyed.key else {
            unreachable!("only a filesystem card sends filesystem messages")
        };
        StorageMenuMessage::Filesystem(mount_point, keyed.message)
    }
}

impl TryFrom<StorageMenuMessage> for FilesystemMessage {
    type Error = StorageMenuMessage;

    fn try_from(message: StorageMenuMessage) -> Result<Self, StorageMenuMessage> {
        match message {
            StorageMenuMessage::Filesystem(_mount_point, message) => Ok(message),
            other => Err(other),
        }
    }
}

impl StorageMenu {
    pub(super) fn reconcile_filesystem_cards(&mut self) -> Vec<StorageGroupKey> {
        let Some(discovery) = self.block_discovery.get() else {
            return Vec::new();
        };
        self.groups.retain(|key, _group| match key {
            StorageGroupKey::Filesystem(mount_point) => discovery
                .filesystems
                .iter()
                .any(|mount| mount.primary_mount_point() == mount_point.as_path()),
            StorageGroupKey::FilesystemDiscovery
            | StorageGroupKey::DriveDiscovery
            | StorageGroupKey::Drive(_)
            | StorageGroupKey::PortableDevice(_) => true,
        });
        let fresh_cards: BTreeMap<StorageGroupKey, Box<dyn MenuGroup<StorageMenu>>> = discovery
            .filesystems
            .iter()
            .map(|mount| {
                (
                    StorageGroupKey::Filesystem(mount.primary_mount_point().to_path_buf()),
                    mount,
                )
            })
            .filter(|(key, _mount)| !self.groups.contains_key(key))
            .map(|(key, mount)| {
                let card: Box<dyn MenuGroup<StorageMenu>> =
                    Box::new(FilesystemCard::new(mount.clone()));
                (key, card)
            })
            .collect();
        let fresh_keys: Vec<StorageGroupKey> = fresh_cards.keys().cloned().collect();
        self.groups.extend(fresh_cards);
        Self::settle_undiscovered(
            &mut self.groups,
            StorageGroupKey::FilesystemDiscovery,
            UndiscoveredStorage::Filesystems,
            discovery.filesystems.len(),
        )
        .into_iter()
        .chain(fresh_keys)
        .collect()
    }
}
