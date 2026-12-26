use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    disk_storage::block_filesystem_mounts::{
        BlockFilesystemDiscovery, BlockFilesystemDiscoverySource,
    },
};
use sottomano_toml_config::Config;

use super::{
    StorageMenu,
    mtp_device_group::MtpDeviceMessage,
    physical_drive_group::{DiscoveryHistory, PhysicalDriveMessage},
    storage_space_group::StorageSpaceMessage,
};

#[derive(Debug, Clone)]
pub enum StorageMenuMessage {
    BlockDiscovery(
        Result<BlockFilesystemDiscovery, <BlockFilesystemDiscoverySource as Source>::SourceError>,
    ),
    StorageSpace(StorageSpaceMessage),
    PhysicalDrive(PhysicalDriveMessage),
    MtpDevice(MtpDeviceMessage),
    Shared(NodeStateMessage),
}

impl PanelNode for StorageMenu {
    type Message = StorageMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, StorageMenuMessage> {
        let child_place = match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                DrawPlacement::GroupRow(layout)
            }
            DrawPlacement::PanelItem => DrawPlacement::PanelItem,
            DrawPlacement::Handle(_) => return Space::new().into(),
        };
        let children = [
            self.storage_space_group
                .view(config, clock, child_place, (), &self.block_discovery)
                .map(StorageMenuMessage::StorageSpace),
            self.physical_drive_group
                .view(config, clock, child_place, (), &self.block_discovery)
                .map(StorageMenuMessage::PhysicalDrive),
            self.mtp_device_group
                .view(config, clock, child_place, (), ())
                .map(StorageMenuMessage::MtpDevice),
        ];
        match child_place {
            DrawPlacement::PanelItem => Row::with_children(children).into(),
            DrawPlacement::IndicatorRow(_)
            | DrawPlacement::GroupRow(_)
            | DrawPlacement::Handle(_) => Column::with_children(children).into(),
        }
    }
    fn update(
        &mut self,
        message: StorageMenuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<StorageMenuMessage> {
        match message {
            StorageMenuMessage::BlockDiscovery(delivery) => {
                let history = match self.block_discovery.get() {
                    Some(_) => DiscoveryHistory::LaterDelivery,
                    None => DiscoveryHistory::FirstDelivery,
                };
                self.block_discovery.receive(delivery, clock);
                NodeAction::Batch(vec![
                    self.storage_space_group
                        .update(
                            StorageSpaceMessage::DiscoveryRenewed,
                            config,
                            clock,
                            &self.block_discovery,
                        )
                        .map(StorageMenuMessage::StorageSpace),
                    self.physical_drive_group
                        .update(
                            PhysicalDriveMessage::DiscoveryRenewed(history),
                            config,
                            clock,
                            &self.block_discovery,
                        )
                        .map(StorageMenuMessage::PhysicalDrive),
                ])
            }
            StorageMenuMessage::StorageSpace(message) => self
                .storage_space_group
                .update(message, config, clock, &self.block_discovery)
                .map(StorageMenuMessage::StorageSpace),
            StorageMenuMessage::PhysicalDrive(message) => self
                .physical_drive_group
                .update(message, config, clock, &self.block_discovery)
                .map(StorageMenuMessage::PhysicalDrive),
            StorageMenuMessage::MtpDevice(message) => self
                .mtp_device_group
                .update(message, config, clock, ())
                .map(StorageMenuMessage::MtpDevice),
            StorageMenuMessage::Shared(shared) => NodeAction::Batch(vec![
                self.storage_space_group
                    .update(
                        StorageSpaceMessage::Shared(shared.clone()),
                        config,
                        clock,
                        &self.block_discovery,
                    )
                    .map(StorageMenuMessage::StorageSpace),
                self.physical_drive_group
                    .update(
                        PhysicalDriveMessage::Shared(shared.clone()),
                        config,
                        clock,
                        &self.block_discovery,
                    )
                    .map(StorageMenuMessage::PhysicalDrive),
                self.mtp_device_group
                    .update(MtpDeviceMessage::Shared(shared), config, clock, ())
                    .map(StorageMenuMessage::MtpDevice),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<StorageMenuMessage> {
        Subscription::batch([
            source_subscription(BlockFilesystemDiscoverySource)
                .map(StorageMenuMessage::BlockDiscovery),
            self.storage_space_group
                .subscription(config, &self.block_discovery)
                .map(StorageMenuMessage::StorageSpace),
            self.physical_drive_group
                .subscription(config, &self.block_discovery)
                .map(StorageMenuMessage::PhysicalDrive),
            self.mtp_device_group
                .subscription(config, ())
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
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, StorageMenuMessage>> {
        self.storage_space_group
            .cascade_groups(&self.block_discovery, config, clock, layout, open_submenus)
            .into_iter()
            .map(|group| group.map(StorageMenuMessage::StorageSpace))
            .chain(
                self.physical_drive_group
                    .cascade_groups(&self.block_discovery, config, clock, layout, open_submenus)
                    .into_iter()
                    .map(|group| group.map(StorageMenuMessage::PhysicalDrive)),
            )
            .chain(
                self.mtp_device_group
                    .cascade_groups(config, clock, layout, open_submenus)
                    .into_iter()
                    .map(|group| group.map(StorageMenuMessage::MtpDevice)),
            )
            .collect()
    }
}
