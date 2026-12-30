use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, ListedIndicator, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_keys::portable_device_indicators::PortableDeviceIndicatorKey,
    menu_handles::menu_group_keys::StorageGroupKey,
};
use sottomano_system_readings::portable_media_devices::{
    DeviceStorageAccess, PortableMediaDevice, PortableMediaDevicesSource,
};
use sottomano_toml_config::Config;

use super::{
    device_access::{DeviceAccess, DeviceLock, used_gauge, whole_device_used_percent},
    storage_space::StorageSpace,
};
use crate::storage_menu::{StorageInput, StorageMenu};

pub struct PortableDeviceCard {
    pub device: PortableMediaDevice,
    pub indicators:
        BTreeMap<PortableDeviceIndicatorKey, Box<dyn IndicatorNode<PortableDeviceCard>>>,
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for PortableDeviceCard {
    type ChildKey = PortableDeviceIndicatorKey;
    type Child = dyn IndicatorNode<PortableDeviceCard>;
    type ChildMessage = NodeStateMessage;
    type ChildInput<'parent> = PortableDeviceInput<'parent>;
    type Message = PortableDeviceMessage;

    fn child_keys(&self) -> impl Iterator<Item = PortableDeviceIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for PortableDeviceCard {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.device.name)
    }
}

impl PortableDeviceCard {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::DeviceTablet(Weight::Regular).into()
    }

    #[must_use]
    pub fn new(device: PortableMediaDevice) -> Self {
        Self {
            device,
            indicators: BTreeMap::new(),
            state: GroupState::default(),
        }
    }

    fn reconcile_indicators(&mut self, group_key: &StorageGroupKey) {
        let storage_access = &self.device.storage_access;
        self.indicators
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
            DeviceStorageAccess::Locked => Self::renew_indicator(
                &mut self.indicators,
                (
                    PortableDeviceIndicatorKey::DeviceLock,
                    Box::new(DeviceLock::default()),
                ),
                group_key,
                &self.state,
            ),
            DeviceStorageAccess::HeldByAnotherProgram => Self::renew_indicator(
                &mut self.indicators,
                (
                    PortableDeviceIndicatorKey::DeviceAccess,
                    Box::new(DeviceAccess::default()),
                ),
                group_key,
                &self.state,
            ),
            DeviceStorageAccess::Unlocked(storages) => storages.iter().for_each(|storage| {
                Self::renew_indicator(
                    &mut self.indicators,
                    (
                        PortableDeviceIndicatorKey::DeviceStorage {
                            description: storage.description.clone(),
                        },
                        Box::new(StorageSpace::new(storage.description.clone())),
                    ),
                    group_key,
                    &self.state,
                );
            }),
        }
    }
}

impl GroupNode for PortableDeviceCard {
    type Parent = StorageMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::from(&DeviceLock::default() as &dyn IndicatorNode<PortableDeviceCard>),
            ListedIndicator::from(
                &DeviceAccess::default() as &dyn IndicatorNode<PortableDeviceCard>
            ),
            ListedIndicator::discovered(
                StorageSpace::discovered_glyph(),
                "Each storage",
                StorageSpace::listed_sections(),
            ),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: StorageInput<'node>) -> PortableDeviceInput<'node> {
        PortableDeviceInput {
            device: &self.device,
            devices: input.portable_devices,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        _input: StorageInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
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
        }
    }

    fn update(
        &mut self,
        group_key: &StorageGroupKey,
        message: PortableDeviceMessage,
        input: StorageInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PortableDeviceMessage> {
        match message {
            PortableDeviceMessage::Indicator(keyed) => {
                let input = PortableDeviceInput {
                    device: &self.device,
                    devices: input.portable_devices,
                };
                Self::update_indicator(
                    &mut self.indicators,
                    keyed,
                    input,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            PortableDeviceMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn parent_reading_changed(
        &mut self,
        group_key: &StorageGroupKey,
        input: StorageInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<PortableDeviceMessage> {
        if let Some(portable_devices) = input.portable_devices.get()
            && let Some(device) = portable_devices
                .devices
                .iter()
                .find(|device| device.instance_key == self.device.instance_key)
        {
            self.device = device.clone();
            self.reconcile_indicators(group_key);
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        _input: StorageInput<'_>,
        _config: &Config,
    ) -> Subscription<PortableDeviceMessage> {
        Subscription::none()
    }
}
