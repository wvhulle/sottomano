use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::{
    BarMessageRoute, BarNode, BarZone, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::menu_handles::menu_paths::{TopMenuPath, TopZoneKey};
use sottomano_toml_config::{Config, SecretPaths};
use sottomano_top_center_zone::{TopCenterMessage, TopCenterZone};
use sottomano_top_end_zone::{TopEndMessage, TopEndZone};
use sottomano_top_start_zone::{TopStartMessage, TopStartZone};

use super::BarInput;

#[derive(Debug, Clone)]
pub enum TopBarMessage {
    Start(TopStartMessage),
    Center(TopCenterMessage),
    End(TopEndMessage),
    Shared(NodeStateMessage),
}

impl TryFrom<TopBarMessage> for TopStartMessage {
    type Error = TopBarMessage;

    fn try_from(message: TopBarMessage) -> Result<Self, TopBarMessage> {
        match message {
            TopBarMessage::Start(message) => Ok(message),
            TopBarMessage::Shared(shared) => Ok(TopStartMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<TopStartMessage> for TopBarMessage {
    fn from(message: TopStartMessage) -> Self {
        TopBarMessage::Start(message)
    }
}

impl TryFrom<TopBarMessage> for TopCenterMessage {
    type Error = TopBarMessage;

    fn try_from(message: TopBarMessage) -> Result<Self, TopBarMessage> {
        match message {
            TopBarMessage::Center(message) => Ok(message),
            TopBarMessage::Shared(shared) => Ok(TopCenterMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<TopCenterMessage> for TopBarMessage {
    fn from(message: TopCenterMessage) -> Self {
        TopBarMessage::Center(message)
    }
}

impl TryFrom<TopBarMessage> for TopEndMessage {
    type Error = TopBarMessage;

    fn try_from(message: TopBarMessage) -> Result<Self, TopBarMessage> {
        match message {
            TopBarMessage::End(message) => Ok(message),
            TopBarMessage::Shared(shared) => Ok(TopEndMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<TopEndMessage> for TopBarMessage {
    fn from(message: TopEndMessage) -> Self {
        TopBarMessage::End(message)
    }
}

pub struct TopBar {
    pub zones: BTreeMap<TopZoneKey, Box<dyn BarZone<TopBar>>>,
}

impl TopBar {
    #[must_use]
    pub fn new(config: &Config, secrets: &SecretPaths) -> Self {
        let zones: [(TopZoneKey, Box<dyn BarZone<TopBar>>); 3] = [
            (TopZoneKey::Start, Box::new(TopStartZone::from(secrets))),
            (
                TopZoneKey::Center,
                Box::new(TopCenterZone::new(config, secrets)),
            ),
            (TopZoneKey::End, Box::new(TopEndZone::new(config, secrets))),
        ];
        Self {
            zones: BTreeMap::from(zones),
        }
    }
}

impl Index<TopZoneKey> for TopBar {
    type Output = dyn BarZone<TopBar>;

    fn index(&self, key: TopZoneKey) -> &Self::Output {
        self.zones[&key].as_ref()
    }
}

impl Display for TopBar {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Top")
    }
}

impl PanelNode for TopBar {
    type ChildKey = TopZoneKey;
    type Child = dyn BarZone<TopBar>;
    type ChildMessage = TopBarMessage;
    type ChildInput<'parent> = BarInput<'parent>;
    type Message = TopBarMessage;

    fn child_keys(&self) -> impl Iterator<Item = TopZoneKey> {
        self.zones.keys().copied()
    }
}

impl BarNode for TopBar {
    type MenuPath = TopMenuPath;

    fn message_route(message: &TopBarMessage) -> BarMessageRoute<TopZoneKey> {
        match message {
            TopBarMessage::Start(_) => BarMessageRoute::Zone(TopZoneKey::Start),
            TopBarMessage::Center(_) => BarMessageRoute::Zone(TopZoneKey::Center),
            TopBarMessage::End(_) => BarMessageRoute::Zone(TopZoneKey::End),
            TopBarMessage::Shared(_) => BarMessageRoute::EveryZone,
        }
    }

    fn zones_mut(&mut self) -> &mut BTreeMap<TopZoneKey, Box<dyn BarZone<TopBar>>> {
        &mut self.zones
    }
}
