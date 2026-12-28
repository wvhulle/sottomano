use sottomano_panel_nodes::group_indicators::node_tree::{
    KeyedGroupMessage, MenuGroup, settle_discovered_groups,
};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    menu_handles::menu_group_keys::StorageGroupKey,
};
use sottomano_system_readings::disk_storage::{
    block_filesystem_mounts::{BlockFilesystemDiscovery, KernelDevice},
    whole_disk_space_occupancy::DiskSpaceOccupancySource,
};

pub use self::disk_drive_card::{DiskDriveCard, DiskDriveMessage};
use super::{
    StorageMenu, menu_routing::StorageMenuMessage, undiscovered_storage_group::UndiscoveredStorage,
};

mod bcachefs_member;
pub(crate) mod disk_drive_card;
mod disk_space;
mod disk_transfer;
mod drive_health;
mod drive_notices;

const HARD_DRIVES_GLYPH: Phosphor = Phosphor::HardDrives(Weight::Regular);

fn disk_group_identity(disk: &KernelDevice) -> IndicatorGroupKey {
    IndicatorGroupKey::durable(IndicatorGroupFamily::PhysicalDrive, disk.name.clone())
}

fn disk_group_title(discovery: &BlockFilesystemDiscovery, disk: &KernelDevice) -> NodeName {
    match discovery.drive_models.get(disk) {
        Some(model) => NodeName::Named(model.clone().into()),
        None => NodeName::Named(
            format!(
                "{} {}",
                IndicatorGroupFamily::PhysicalDrive.title(),
                disk.name
            )
            .into(),
        ),
    }
}

fn occupancy_source(
    discovery: &BlockFilesystemDiscovery,
    disk: &KernelDevice,
) -> DiskSpaceOccupancySource {
    DiskSpaceOccupancySource {
        disk: disk.clone(),
        filesystems: discovery.filesystems.clone(),
    }
}

impl From<KeyedGroupMessage<StorageGroupKey, DiskDriveMessage>> for StorageMenuMessage {
    fn from(keyed: KeyedGroupMessage<StorageGroupKey, DiskDriveMessage>) -> Self {
        let StorageGroupKey::Drive(disk) = keyed.key else {
            unreachable!("only a drive card sends drive messages")
        };
        StorageMenuMessage::Drive(disk, keyed.message)
    }
}

impl TryFrom<StorageMenuMessage> for DiskDriveMessage {
    type Error = StorageMenuMessage;

    fn try_from(message: StorageMenuMessage) -> Result<Self, StorageMenuMessage> {
        match message {
            StorageMenuMessage::Drive(_disk, message) => Ok(message),
            other => Err(other),
        }
    }
}

impl StorageMenu {
    pub(super) fn drive_devices(&self) -> Vec<KernelDevice> {
        self.groups
            .keys()
            .filter_map(|key| match key {
                StorageGroupKey::Drive(disk) => Some(disk.clone()),
                StorageGroupKey::FilesystemDiscovery
                | StorageGroupKey::Filesystem(_)
                | StorageGroupKey::DriveDiscovery
                | StorageGroupKey::PortableDevice(_) => None,
            })
            .collect()
    }

    pub(super) fn reconcile_drive_cards(&mut self) -> Vec<StorageGroupKey> {
        let Some(discovery) = self.block_discovery.get() else {
            return Vec::new();
        };
        let whole_disks = discovery.whole_disks();
        let discovered = whole_disks.iter().map(|disk| {
            (
                StorageGroupKey::Drive(disk.clone()),
                move || -> Box<dyn MenuGroup<StorageMenu>> {
                    Box::new(DiskDriveCard::new(
                        disk.clone(),
                        disk_group_identity(disk),
                        disk_group_title(discovery, disk),
                        occupancy_source(discovery, disk),
                    ))
                },
            )
        });
        let fresh_keys = settle_discovered_groups(
            &mut self.groups,
            |key| matches!(key, StorageGroupKey::Drive(_)),
            discovered,
        );
        Self::settle_undiscovered(
            &mut self.groups,
            StorageGroupKey::DriveDiscovery,
            UndiscoveredStorage::Drives,
            whole_disks.len(),
        )
        .into_iter()
        .chain(fresh_keys)
        .collect()
    }
}
