use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, DrawPlacement, GroupFilling, GroupHeadline, GroupNode, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures, NodeStateMessage,
    NodeValue, group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::StorageGroupKey,
};
use sottomano_toml_config::Config;

use super::{
    StorageInput, StorageMenu, menu_routing::StorageMenuMessage,
    mount_discovery::mount_discovery_section,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndiscoveredStorage {
    Filesystems,
    Drives,
}

impl From<UndiscoveredStorage> for IndicatorGroupFamily {
    fn from(storage: UndiscoveredStorage) -> Self {
        match storage {
            UndiscoveredStorage::Filesystems => IndicatorGroupFamily::StorageSpace,
            UndiscoveredStorage::Drives => IndicatorGroupFamily::PhysicalDrive,
        }
    }
}

pub struct UndiscoveredStorageGroup {
    pub storage: UndiscoveredStorage,
    pub indicators: BTreeMap<Infallible, Box<dyn IndicatorNode<UndiscoveredStorageGroup>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum UndiscoveredStorageMessage {
    Indicator(KeyedChildEvent<Infallible, Infallible>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<Infallible, Infallible>> for UndiscoveredStorageMessage {
    fn from(event: KeyedChildEvent<Infallible, Infallible>) -> Self {
        UndiscoveredStorageMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for UndiscoveredStorageMessage {
    fn from(message: NodeStateMessage) -> Self {
        UndiscoveredStorageMessage::State(message)
    }
}

impl From<KeyedGroupMessage<StorageGroupKey, UndiscoveredStorageMessage>> for StorageMenuMessage {
    fn from(keyed: KeyedGroupMessage<StorageGroupKey, UndiscoveredStorageMessage>) -> Self {
        StorageMenuMessage::Undiscovered(keyed.key, keyed.message)
    }
}

impl TryFrom<StorageMenuMessage> for UndiscoveredStorageMessage {
    type Error = StorageMenuMessage;

    fn try_from(message: StorageMenuMessage) -> Result<Self, StorageMenuMessage> {
        match message {
            StorageMenuMessage::Undiscovered(_key, message) => Ok(message),
            other => Err(other),
        }
    }
}

impl From<UndiscoveredStorage> for UndiscoveredStorageGroup {
    fn from(storage: UndiscoveredStorage) -> Self {
        Self {
            storage,
            indicators: BTreeMap::new(),
            state: GroupState::default(),
        }
    }
}

impl Index<Infallible> for UndiscoveredStorageGroup {
    type Output = dyn IndicatorNode<UndiscoveredStorageGroup>;

    fn index(&self, key: Infallible) -> &Self::Output {
        match key {}
    }
}

impl Display for UndiscoveredStorageGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::from(self.storage).title())
    }
}

impl PanelNode for UndiscoveredStorageGroup {
    type ChildKey = Infallible;
    type Child = dyn IndicatorNode<UndiscoveredStorageGroup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = StorageInput<'parent>;
    type Message = UndiscoveredStorageMessage;

    fn child_keys(&self) -> impl Iterator<Item = Infallible> {
        self.indicators.keys().copied()
    }
}

impl UndiscoveredStorageGroup {
    const fn storage_glyph(&self) -> Phosphor {
        match self.storage {
            UndiscoveredStorage::Filesystems => Phosphor::Archive(Weight::Regular),
            UndiscoveredStorage::Drives => Phosphor::Cylinder(Weight::Regular),
        }
    }
}

impl GroupNode for UndiscoveredStorageGroup {
    type Parent = StorageMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn filling(&self, _input: StorageInput<'_>, _clock: Clock) -> GroupFilling {
        GroupFilling::Filled
    }

    fn child_input<'node>(&'node self, input: StorageInput<'node>) -> StorageInput<'node> {
        input
    }

    fn node_glyph(&self) -> IconGlyph {
        self.storage_glyph().into()
    }

    fn headline<'node>(
        &'node self,
        input: StorageInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let glyph = self.storage_glyph();
        GroupHeadline {
            title: self.to_string(),
            icon: IconGlyph::from(glyph).view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Shown(
                NodeValue::from(input.block_discovery)
                    .view(config, |_discovery| Space::new().into()),
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: StorageInput<'node>,
        _config: &'node Config,
        _clock: Clock,
    ) -> CardOffer {
        match self.storage {
            UndiscoveredStorage::Filesystems => CardOffer::Card(
                NodeGestures::<UndiscoveredStorageMessage>::default()
                    .hover_card([mount_discovery_section(input.block_discovery)]),
            ),
            UndiscoveredStorage::Drives => CardOffer::NoCard,
        }
    }

    fn update(
        &mut self,
        group_key: &StorageGroupKey,
        message: UndiscoveredStorageMessage,
        _input: StorageInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<UndiscoveredStorageMessage> {
        match message {
            UndiscoveredStorageMessage::Indicator(keyed) => match keyed.key {},
            UndiscoveredStorageMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: StorageInput<'_>,
        _config: &Config,
    ) -> Subscription<UndiscoveredStorageMessage> {
        Subscription::none()
    }
}
