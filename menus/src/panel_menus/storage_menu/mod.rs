use crate::group_indicators::panel_node::ErasedNode;

pub mod menu_routing;
mod mount_discovery;
pub mod mtp_device_group;
pub mod physical_drive_group;
pub mod storage_space_group;

use self::{
    mtp_device_group::MtpDeviceGroup, physical_drive_group::PhysicalDriveGroup,
    storage_space_group::StorageSpaceGroup,
};

#[derive(Default)]
pub struct StorageMenu {
    pub storage_space_group: StorageSpaceGroup,
    pub physical_drive_group: PhysicalDriveGroup,
    pub mtp_device_group: MtpDeviceGroup,
}

impl StorageMenu {
    #[must_use]
    pub fn group_nodes(&self) -> Vec<ErasedNode<'_>> {
        self.storage_space_group
            .group_nodes()
            .into_iter()
            .chain(self.physical_drive_group.group_nodes())
            .chain(self.mtp_device_group.group_nodes())
            .collect()
    }
}
