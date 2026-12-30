use std::{collections::BTreeMap, path::PathBuf};

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, ListedGroup, MenuNode, NodeAction, NodeStateMessage, panel_node::PanelNode,
    renew_groups, share_state_change,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::StorageGroupKey,
    notification_toasts::membership_changes::MemberBaseline,
};
use sottomano_system_readings::{
    Source,
    disk_storage::block_filesystem_mounts::{
        BlockFilesystemDiscovery, BlockFilesystemDiscoverySource, KernelDevice,
    },
    gamepad_steer_properties::ConnectedControllersSource,
    portable_media_devices::{PortableMediaDevices, PortableMediaDevicesSource},
};
use sottomano_toml_config::Config;

use super::{
    StorageInput, StorageMenu, mtp_device_group::PortableDeviceMessage,
    physical_drive_group::DiskDriveMessage, storage_space_group::FilesystemMessage,
    undiscovered_storage_group::UndiscoveredStorageMessage,
};
use crate::{
    TopStartZone,
    storage_menu::{
        mtp_device_group::portable_device_card::PortableDeviceCard,
        physical_drive_group::disk_drive_card::{DiskDriveCard, drive_indicators},
        storage_space_group::mounted_filesystem_group::{FilesystemCard, filesystem_indicators},
    },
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

impl MenuNode for StorageMenu {
    type Zone = TopStartZone;

    fn discovered_groups() -> Vec<ListedGroup> {
        vec![
            ListedGroup::discovered::<FilesystemCard>(
                IndicatorGroupFamily::StorageSpace,
                FilesystemCard::discovered_glyph(),
                &filesystem_indicators(),
            )
            .with_discovered(FilesystemCard::discovered_indicators()),
            ListedGroup::discovered::<DiskDriveCard>(
                IndicatorGroupFamily::PhysicalDrive,
                DiskDriveCard::discovered_glyph(),
                &drive_indicators(),
            )
            .with_discovered(DiskDriveCard::discovered_indicators()),
            ListedGroup::discovered::<PortableDeviceCard>(
                IndicatorGroupFamily::PortableDevice,
                PortableDeviceCard::discovered_glyph(),
                &BTreeMap::new(),
            )
            .with_discovered(PortableDeviceCard::discovered_indicators()),
        ]
    }

    fn child_input<'node>(
        &'node self,
        _connected_controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        _config: &'node Config,
    ) -> Self::ChildInput<'node> {
        self.input()
    }

    fn update(
        &mut self,
        message: StorageMenuMessage,
        _connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
        config: &Config,
        clock: Clock,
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
                return share_state_change(&mut self.groups, shared, input, config, clock);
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

    fn subscription<'node>(
        &'node self,
        _connected_controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        config: &'node Config,
    ) -> Subscription<StorageMenuMessage> {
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
