use crate::{
    group_indicators::panel_node::BoxedNode, group_menus::group_menu_state::GroupMenuState,
};
mod block_filesystem_discovery_indicator;
pub mod menu_routing;
pub mod mtp_device_group;
pub mod physical_drive_group;
pub mod storage_space_group;

use sottomano_toml_config::Config;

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

impl StorageMenu {}

impl StorageMenu {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
    ) -> Vec<BoxedNode<'model>> {
        self.storage_space_group
            .group_nodes(config, node_states)
            .into_iter()
            .chain(self.physical_drive_group.group_nodes(config, node_states))
            .chain(self.mtp_device_group.group_nodes(config, node_states))
            .collect()
    }
}
