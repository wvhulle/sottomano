mod block_filesystem_discovery_indicator;
pub mod menu_routing;
pub mod mtp_device_group;
pub mod physical_drive_group;
pub mod storage_space_group;

use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use self::{
    mtp_device_group::MtpDeviceGroup, physical_drive_group::PhysicalDriveGroup,
    storage_space_group::StorageSpaceGroup,
};
use crate::group_indicators::{
    indicator_group_content::IndicatorGroupContent, panel_node::NodeAlerts,
};

#[derive(Default)]
pub struct StorageMenu {
    pub storage_space_group: StorageSpaceGroup,
    pub physical_drive_group: PhysicalDriveGroup,
    pub mtp_device_group: MtpDeviceGroup,
}

impl StorageMenu {
    pub fn collapse(&mut self) {
        self.storage_space_group.collapse();
        self.physical_drive_group.collapse();
        self.mtp_device_group.collapse();
    }

    #[must_use]
    pub fn group_contents<'view>(
        &'view self,
        config: &'view Config,
    ) -> Vec<IndicatorGroupContent<'view>> {
        let locale = config.calendar.locale;
        self.storage_space_group
            .group_contents(locale)
            .into_iter()
            .chain(self.physical_drive_group.group_contents(locale))
            .chain(self.mtp_device_group.group_contents())
            .collect()
    }

    #[must_use]
    pub fn handle_alerts(&self, config: &Config, clock: Clock) -> NodeAlerts {
        let locale = config.calendar.locale;
        [
            self.storage_space_group.handle_alerts(locale, clock),
            self.physical_drive_group.handle_alerts(locale, clock),
        ]
        .into_iter()
        .collect()
    }
}
