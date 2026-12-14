use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_system_readings::disk_storage::block_filesystem_mounts::BlockFilesystemDiscovery;
use sottomano_toml_config::Config;

use self::{
    mtp_device_group::MtpDeviceGroup, physical_drive_group::PhysicalDriveGroup,
    storage_space_group::StorageSpaceGroup,
};

pub mod menu_routing;
mod mount_discovery;
pub mod mtp_device_group;
pub mod physical_drive_group;
pub mod storage_space_group;

pub struct StorageMenu {
    pub block_discovery: LatestSourceValue<BlockFilesystemDiscovery>,
    pub storage_space_group: StorageSpaceGroup,
    pub physical_drive_group: PhysicalDriveGroup,
    pub mtp_device_group: MtpDeviceGroup,
}

impl StorageMenu {
    #[must_use]
    pub fn new() -> Self {
        Self {
            block_discovery: LatestSourceValue::default(),
            storage_space_group: StorageSpaceGroup::new(),
            physical_drive_group: PhysicalDriveGroup::new(),
            mtp_device_group: MtpDeviceGroup::new(),
        }
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        let identity = &key.group;
        let row = &NodeName::Named(key.name.clone());
        match identity.family {
            IndicatorGroupFamily::StorageSpace => {
                self.storage_space_group
                    .card(&self.block_discovery, identity, row, config, clock)
            }
            IndicatorGroupFamily::PhysicalDrive => {
                self.physical_drive_group.card(identity, row, config, clock)
            }
            IndicatorGroupFamily::PortableDevice => {
                self.mtp_device_group.card(identity, row, config, clock)
            }
            _ => None,
        }
    }
}
