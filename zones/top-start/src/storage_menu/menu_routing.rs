use std::path::PathBuf;

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, change_groups,
    panel_node::PanelNode as IndexedNode, renew_groups,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    menu_handles::{menu_group_keys::StorageGroupKey, node_key::NodeKey},
    notification_toasts::membership_changes::MemberBaseline,
};
use sottomano_system_readings::{
    Source,
    disk_storage::block_filesystem_mounts::{
        BlockFilesystemDiscovery, BlockFilesystemDiscoverySource, KernelDevice,
    },
    portable_media_devices::{PortableMediaDevices, PortableMediaDevicesSource},
};
use sottomano_toml_config::Config;

use super::{
    StorageInput, StorageMenu, mtp_device_group::PortableDeviceMessage,
    physical_drive_group::DiskDriveMessage, storage_space_group::FilesystemMessage,
    undiscovered_storage_group::UndiscoveredStorageMessage,
};

#[derive(Debug, Clone)]
pub enum StorageMenuMessage {
    BlockDiscovery(
        Result<BlockFilesystemDiscovery, <BlockFilesystemDiscoverySource as Source>::SourceError>,
    ),
    PortableDevices(
        Result<PortableMediaDevices, <PortableMediaDevicesSource as Source>::SourceError>,
    ),
    Filesystem(PathBuf, FilesystemMessage),
    Drive(KernelDevice, DiskDriveMessage),
    PortableDevice(String, PortableDeviceMessage),
    Undiscovered(StorageGroupKey, UndiscoveredStorageMessage),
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
        (): (),
        (): (),
    ) -> Element<'node, StorageMenuMessage> {
        let groups = self.group_views(self.input(), config, clock, placement);
        match placement {
            DrawPlacement::PanelItem => Row::with_children(groups).into(),
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(groups).into()
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: StorageMenuMessage,
        config: &Config,
        clock: Clock,
        (): (),
    ) -> NodeAction<StorageMenuMessage> {
        let group_key = match &message {
            StorageMenuMessage::Filesystem(mount_point, _message) => {
                StorageGroupKey::Filesystem(mount_point.clone())
            }
            StorageMenuMessage::Drive(disk, _message) => StorageGroupKey::Drive(disk.clone()),
            StorageMenuMessage::PortableDevice(instance_key, _message) => {
                StorageGroupKey::PortableDevice(instance_key.clone())
            }
            StorageMenuMessage::Undiscovered(key, _message) => key.clone(),
            StorageMenuMessage::BlockDiscovery(delivery) => {
                let baseline = match self.block_discovery.get() {
                    Some(_) => MemberBaseline::Delivered(self.drive_devices()),
                    None => MemberBaseline::Awaiting,
                };
                self.block_discovery.receive(delivery.clone(), clock);
                let fresh_keys: Vec<StorageGroupKey> = self
                    .reconcile_filesystem_cards()
                    .into_iter()
                    .chain(self.reconcile_drive_cards())
                    .collect();
                let renewed = renew_groups(
                    &mut self.groups,
                    |_key| true,
                    &fresh_keys,
                    &self.stored,
                    StorageInput {
                        block_discovery: &self.block_discovery,
                        portable_devices: &self.portable_devices,
                    },
                    config,
                    clock,
                );
                return self
                    .drive_membership_notices(&baseline, config)
                    .into_iter()
                    .map(NodeAction::Notify)
                    .chain([renewed])
                    .collect();
            }
            StorageMenuMessage::PortableDevices(delivery) => {
                let baseline = match self.portable_devices.get() {
                    Some(portable_devices) => {
                        MemberBaseline::Delivered(portable_devices.devices.clone())
                    }
                    None => MemberBaseline::Awaiting,
                };
                self.portable_devices.receive(delivery.clone(), clock);
                let fresh_keys = self.reconcile_portable_cards();
                let renewed = renew_groups(
                    &mut self.groups,
                    |_key| true,
                    &fresh_keys,
                    &self.stored,
                    StorageInput {
                        block_discovery: &self.block_discovery,
                        portable_devices: &self.portable_devices,
                    },
                    config,
                    clock,
                );
                return self
                    .portable_membership_notices(&baseline, config)
                    .into_iter()
                    .map(NodeAction::Notify)
                    .chain([renewed])
                    .collect();
            }
            StorageMenuMessage::Shared(shared) => {
                self.session_bus.adopt(shared);
                self.stored.update(shared);
                let input = StorageInput {
                    block_discovery: &self.block_discovery,
                    portable_devices: &self.portable_devices,
                };
                return change_groups(&mut self.groups, |key, group| {
                    group.state_changed(key, shared.clone(), input, config, clock)
                });
            }
        };
        let input = StorageInput {
            block_discovery: &self.block_discovery,
            portable_devices: &self.portable_devices,
        };
        match self.groups.get_mut(&group_key) {
            Some(group) => group.update(group_key, message, input, config, clock),
            None => NodeAction::None,
        }
    }

    fn subscription(&self, config: &Config, (): ()) -> Subscription<StorageMenuMessage> {
        Subscription::batch([
            source_subscription(BlockFilesystemDiscoverySource)
                .map(StorageMenuMessage::BlockDiscovery),
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(PortableMediaDevicesSource { session_bus })
                })
                .map(StorageMenuMessage::PortableDevices),
            self.group_subscriptions(self.input(), config),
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
        self.group_cascades(self.input(), config, clock, layout, open_submenus)
    }
}
