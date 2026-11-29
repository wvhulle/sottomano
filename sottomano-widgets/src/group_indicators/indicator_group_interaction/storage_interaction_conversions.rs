use super::IndicatorGroupInteraction;
use crate::panel_menus::storage_menu::{
    mtp_device_group::MtpDeviceInteraction, physical_drive_group::DriveInteraction,
    storage_space_group::StorageInteraction,
};

impl From<StorageInteraction> for IndicatorGroupInteraction {
    fn from(interaction: StorageInteraction) -> Self {
        IndicatorGroupInteraction::Storage(interaction)
    }
}

impl From<DriveInteraction> for IndicatorGroupInteraction {
    fn from(interaction: DriveInteraction) -> Self {
        IndicatorGroupInteraction::Drive(interaction)
    }
}

impl From<MtpDeviceInteraction> for IndicatorGroupInteraction {
    fn from(interaction: MtpDeviceInteraction) -> Self {
        IndicatorGroupInteraction::MtpDevice(interaction)
    }
}
