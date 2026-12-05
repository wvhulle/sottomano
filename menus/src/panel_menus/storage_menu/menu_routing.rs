use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBuses;
use sottomano_toml_config::panel_menus::storage_menu::StorageMenuConfig;

use super::{
    StorageMenu,
    mtp_device_group::{MtpDeviceGroup, MtpDeviceMessage},
    physical_drive_group::{DriveInteraction, DriveMessage},
    storage_space_group::{StorageInteraction, StorageMessage},
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    group_menus::group_source_demand::GroupSourceDemand,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::MenuUpdate,
    },
};

#[derive(Debug)]
pub enum StorageMenuMessage {
    StorageSpace(StorageMessage),
    PhysicalDrive(DriveMessage),
    MtpDevice(MtpDeviceMessage),
}

#[derive(Debug, Clone)]
pub enum StorageMenuInteraction {
    StorageSpace(StorageInteraction),
    PhysicalDrive(DriveInteraction),
}

impl StorageMenu {
    pub fn update(
        &mut self,
        message: StorageMenuMessage,
        clock: Clock,
        config: &StorageMenuConfig,
    ) -> MenuUpdate<StorageMenuMessage> {
        match message {
            StorageMenuMessage::StorageSpace(delivery) => {
                MenuUpdate::from(self.storage_space_group.update(delivery, clock))
                    .map(StorageMenuMessage::StorageSpace)
            }
            StorageMenuMessage::PhysicalDrive(delivery) => MenuUpdate::from(
                self.physical_drive_group
                    .update(delivery, clock, &config.physical_drive.sounds),
            )
            .map(StorageMenuMessage::PhysicalDrive),
            StorageMenuMessage::MtpDevice(delivery) => MenuUpdate::from(
                self.mtp_device_group
                    .update(delivery, clock, &config.mtp_device.sounds),
            )
            .map(StorageMenuMessage::MtpDevice),
        }
    }

    pub fn interact(
        &mut self,
        interaction: StorageMenuInteraction,
        config: &StorageMenuConfig,
    ) -> MenuUpdate<StorageMenuMessage> {
        match interaction {
            StorageMenuInteraction::StorageSpace(interaction) => {
                MenuUpdate::from(self.storage_space_group.interact(interaction))
                    .map(StorageMenuMessage::StorageSpace)
            }
            StorageMenuInteraction::PhysicalDrive(interaction) => MenuUpdate::from(
                self.physical_drive_group
                    .interact(interaction, &config.physical_drive.temperature_sensors),
            )
            .map(StorageMenuMessage::PhysicalDrive),
        }
    }

    pub fn subscription(
        &self,
        config: &StorageMenuConfig,
        source_demand: impl Fn(IndicatorGroupFamily) -> GroupSourceDemand,
    ) -> Subscription<StorageMenuMessage> {
        Subscription::batch([
            self.storage_space_group
                .subscription()
                .map(StorageMenuMessage::StorageSpace),
            self.physical_drive_group
                .subscription(
                    &config.physical_drive.temperature_sensors,
                    source_demand(IndicatorGroupFamily::PhysicalDrive),
                )
                .map(StorageMenuMessage::PhysicalDrive),
        ])
    }

    pub fn bus_subscription(&self, buses: &DesktopBuses) -> Subscription<StorageMenuMessage> {
        Subscription::batch(
            [MtpDeviceGroup::subscription(buses).map(StorageMenuMessage::MtpDevice)],
        )
    }
}

impl From<StorageMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: StorageMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::Storage(interaction))
    }
}

impl From<StorageInteraction> for IndicatorGroupInteraction {
    fn from(interaction: StorageInteraction) -> Self {
        IndicatorGroupInteraction::from(StorageMenuInteraction::StorageSpace(interaction))
    }
}

impl From<DriveInteraction> for IndicatorGroupInteraction {
    fn from(interaction: DriveInteraction) -> Self {
        IndicatorGroupInteraction::from(StorageMenuInteraction::PhysicalDrive(interaction))
    }
}

impl From<StorageMessage> for PanelMenusMessage {
    fn from(message: StorageMessage) -> Self {
        PanelMenusMessage::Storage(StorageMenuMessage::StorageSpace(message))
    }
}

impl From<DriveMessage> for PanelMenusMessage {
    fn from(message: DriveMessage) -> Self {
        PanelMenusMessage::Storage(StorageMenuMessage::PhysicalDrive(message))
    }
}

impl From<MtpDeviceMessage> for PanelMenusMessage {
    fn from(message: MtpDeviceMessage) -> Self {
        PanelMenusMessage::Storage(StorageMenuMessage::MtpDevice(message))
    }
}
