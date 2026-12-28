use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupKey, NodeName},
    indicator_keys::portable_device_indicators::PortableDeviceIndicatorKey,
};
use sottomano_system_readings::portable_media_devices::{
    DeviceStorageAccess, PortableMediaDevice, PortableMediaDevicesSource,
};
use sottomano_toml_config::Config;

use super::device_access::{
    DeviceAccess, DeviceLock, StorageSpace, used_gauge, whole_device_used_percent,
};

pub struct PortableDeviceCard {
    pub device: PortableMediaDevice,
    pub indicators: ChildNodes<PortableDeviceCard>,
    pub state: GroupState,
}

#[derive(Clone, Copy)]
pub struct PortableDeviceInput<'card> {
    pub device: &'card PortableMediaDevice,
    pub devices: &'card LatestSourceValue<PortableMediaDevicesSource>,
}

#[derive(Debug, Clone)]
pub enum PortableDeviceMessage {
    Indicator(KeyedChildEvent<PortableDeviceIndicatorKey, NodeStateMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<PortableDeviceIndicatorKey, NodeStateMessage>> for PortableDeviceMessage {
    fn from(event: KeyedChildEvent<PortableDeviceIndicatorKey, NodeStateMessage>) -> Self {
        PortableDeviceMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for PortableDeviceMessage {
    fn from(message: NodeStateMessage) -> Self {
        PortableDeviceMessage::State(message)
    }
}

impl Index<PortableDeviceIndicatorKey> for PortableDeviceCard {
    type Output = dyn IndicatorNode<PortableDeviceCard>;

    fn index(&self, key: PortableDeviceIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for PortableDeviceCard {
    type ChildKey = PortableDeviceIndicatorKey;
    type Child = dyn IndicatorNode<PortableDeviceCard>;
    type ChildMessage = NodeStateMessage;
    type ChildInput<'parent> = PortableDeviceInput<'parent>;
    type Message = PortableDeviceMessage;

    fn child_keys(&self) -> impl Iterator<Item = PortableDeviceIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for PortableDeviceCard {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.device.name)
    }
}

impl PortableDeviceCard {
    #[must_use]
    pub fn new(device: PortableMediaDevice, group_key: IndicatorGroupKey) -> Self {
        Self {
            device,
            indicators: ChildNodes::default(),
            state: GroupState::from(group_key),
        }
    }

    pub fn reconcile_indicators(&mut self, device: PortableMediaDevice) {
        self.device = device;
        let storage_access = &self.device.storage_access;
        self.indicators
            .entries
            .retain(|key, _entry| match (key, storage_access) {
                (PortableDeviceIndicatorKey::DeviceLock, DeviceStorageAccess::Locked)
                | (
                    PortableDeviceIndicatorKey::DeviceAccess,
                    DeviceStorageAccess::HeldByAnotherProgram,
                ) => true,
                (
                    PortableDeviceIndicatorKey::DeviceStorage { description },
                    DeviceStorageAccess::Unlocked(storages),
                ) => storages
                    .iter()
                    .any(|storage| storage.description == *description),
                _ => false,
            });
        match storage_access {
            DeviceStorageAccess::Locked => self.indicators.renew_quiet(
                &self.state,
                PortableDeviceIndicatorKey::DeviceLock,
                DeviceLock::default(),
            ),
            DeviceStorageAccess::HeldByAnotherProgram => self.indicators.renew_quiet(
                &self.state,
                PortableDeviceIndicatorKey::DeviceAccess,
                DeviceAccess::default(),
            ),
            DeviceStorageAccess::Unlocked(storages) => storages.iter().for_each(|storage| {
                self.indicators.renew_quiet(
                    &self.state,
                    PortableDeviceIndicatorKey::DeviceStorage {
                        description: storage.description.clone(),
                    },
                    StorageSpace::new(storage.description.clone()),
                );
            }),
        }
    }

    fn input<'card>(
        &'card self,
        devices: &'card LatestSourceValue<PortableMediaDevicesSource>,
    ) -> PortableDeviceInput<'card> {
        PortableDeviceInput {
            device: &self.device,
            devices,
        }
    }

    pub fn rows_view<'node>(
        &'node self,
        devices: &'node LatestSourceValue<PortableMediaDevicesSource>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, PortableDeviceMessage>> {
        self.indicators
            .menu_rows(self.input(devices), &self.state, config, clock, layout)
    }

    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        devices: &'node LatestSourceValue<PortableMediaDevicesSource>,
    ) -> Element<'node, PortableDeviceMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::DeviceTablet(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Shown(match &self.device.storage_access {
                    DeviceStorageAccess::Unlocked(storages) => {
                        used_gauge(config, whole_device_used_percent(storages))
                    }
                    DeviceStorageAccess::Locked | DeviceStorageAccess::HeldByAnotherProgram => {
                        Space::new().into()
                    }
                }),
                gestures: NodeGestures::default(),
            },
            self.input(devices),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    pub fn update(
        &mut self,
        message: PortableDeviceMessage,
        devices: &LatestSourceValue<PortableMediaDevicesSource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PortableDeviceMessage> {
        match message {
            PortableDeviceMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = PortableDeviceInput {
                    device: &self.device,
                    devices,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            PortableDeviceMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn card(
        &self,
        devices: &LatestSourceValue<PortableMediaDevicesSource>,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        self.indicators
            .named_card(row, self.input(devices), config, clock)
    }
}
