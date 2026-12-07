use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use super::{
    StorageMenu, mtp_device_group::MtpDeviceMessage, physical_drive_group::PhysicalDriveMessage,
    storage_space_group::StorageSpaceMessage,
};
use crate::group_indicators::node_tree::{
    CascadeGroup, NodeAction, NodePlace, NodeStateMessage, PanelNode,
};

#[derive(Debug, Clone)]
pub enum StorageMenuMessage {
    StorageSpace(StorageSpaceMessage),
    PhysicalDrive(PhysicalDriveMessage),
    MtpDevice(MtpDeviceMessage),
    Shared(NodeStateMessage),
}

impl PanelNode for StorageMenu {
    type Message = StorageMenuMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, StorageMenuMessage> {
        let child_place = match place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => {
                NodePlace::MenuHeader(layout)
            }
            NodePlace::PanelItem => NodePlace::PanelItem,
            NodePlace::Handle(_) => return Space::new().into(),
        };
        let children = [
            self.storage_space_group
                .view(config, clock, child_place)
                .map(StorageMenuMessage::StorageSpace),
            self.physical_drive_group
                .view(config, clock, child_place)
                .map(StorageMenuMessage::PhysicalDrive),
            self.mtp_device_group
                .view(config, clock, child_place)
                .map(StorageMenuMessage::MtpDevice),
        ];
        match child_place {
            NodePlace::PanelItem => Row::with_children(children).into(),
            NodePlace::MenuRow(_) | NodePlace::MenuHeader(_) | NodePlace::Handle(_) => {
                Column::with_children(children).into()
            }
        }
    }
    fn update(
        &mut self,
        message: StorageMenuMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<StorageMenuMessage> {
        match message {
            StorageMenuMessage::StorageSpace(message) => self
                .storage_space_group
                .update(message, config, clock)
                .map(StorageMenuMessage::StorageSpace),
            StorageMenuMessage::PhysicalDrive(message) => self
                .physical_drive_group
                .update(message, config, clock)
                .map(StorageMenuMessage::PhysicalDrive),
            StorageMenuMessage::MtpDevice(message) => self
                .mtp_device_group
                .update(message, config, clock)
                .map(StorageMenuMessage::MtpDevice),
            StorageMenuMessage::Shared(shared) => NodeAction::Batch(vec![
                self.storage_space_group
                    .update(StorageSpaceMessage::Shared(shared.clone()), config, clock)
                    .map(StorageMenuMessage::StorageSpace),
                self.physical_drive_group
                    .update(PhysicalDriveMessage::Shared(shared.clone()), config, clock)
                    .map(StorageMenuMessage::PhysicalDrive),
                self.mtp_device_group
                    .update(MtpDeviceMessage::Shared(shared), config, clock)
                    .map(StorageMenuMessage::MtpDevice),
            ]),
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<StorageMenuMessage> {
        Subscription::batch([
            self.storage_space_group
                .subscription(config)
                .map(StorageMenuMessage::StorageSpace),
            self.physical_drive_group
                .subscription(config)
                .map(StorageMenuMessage::PhysicalDrive),
            self.mtp_device_group
                .subscription(config)
                .map(StorageMenuMessage::MtpDevice),
        ])
    }
}

impl StorageMenu {
    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, StorageMenuMessage>> {
        self.storage_space_group
            .cascade_groups(config, clock, layout)
            .into_iter()
            .map(|group| group.map(StorageMenuMessage::StorageSpace))
            .chain(
                self.physical_drive_group
                    .cascade_groups(config, clock, layout)
                    .into_iter()
                    .map(|group| group.map(StorageMenuMessage::PhysicalDrive)),
            )
            .chain(
                self.mtp_device_group
                    .cascade_groups(config, clock, layout)
                    .into_iter()
                    .map(|group| group.map(StorageMenuMessage::MtpDevice)),
            )
            .collect()
    }
}
