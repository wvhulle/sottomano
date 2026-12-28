use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_bottom_end_zone::{BottomEndMessage, BottomEndZone};
use sottomano_bottom_start_zone::{BottomStartMessage, BottomStartZone};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BarMessageRoute, BarNode, BarZone, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::menu_handles::menu_paths::{BottomMenuPath, BottomZoneKey};
use sottomano_toml_config::SecretPaths;

use super::BarInput;

#[derive(Debug, Clone)]
pub enum BottomBarMessage {
    Start(BottomStartMessage),
    End(BottomEndMessage),
    Shared(NodeStateMessage),
}

impl TryFrom<BottomBarMessage> for BottomStartMessage {
    type Error = BottomBarMessage;

    fn try_from(message: BottomBarMessage) -> Result<Self, BottomBarMessage> {
        match message {
            BottomBarMessage::Start(message) => Ok(message),
            BottomBarMessage::Shared(shared) => Ok(BottomStartMessage::Shared(shared)),
            other @ BottomBarMessage::End(_) => Err(other),
        }
    }
}

impl From<BottomStartMessage> for BottomBarMessage {
    fn from(message: BottomStartMessage) -> Self {
        BottomBarMessage::Start(message)
    }
}

impl TryFrom<BottomBarMessage> for BottomEndMessage {
    type Error = BottomBarMessage;

    fn try_from(message: BottomBarMessage) -> Result<Self, BottomBarMessage> {
        match message {
            BottomBarMessage::End(message) => Ok(message),
            BottomBarMessage::Shared(shared) => Ok(BottomEndMessage::Shared(shared)),
            other @ BottomBarMessage::Start(_) => Err(other),
        }
    }
}

impl From<BottomEndMessage> for BottomBarMessage {
    fn from(message: BottomEndMessage) -> Self {
        BottomBarMessage::End(message)
    }
}

pub struct BottomBar {
    pub zones: BTreeMap<BottomZoneKey, Box<dyn BarZone<BottomBar>>>,
}

impl BottomBar {
    #[must_use]
    pub fn new(secrets: &SecretPaths) -> Self {
        let zones: [(BottomZoneKey, Box<dyn BarZone<BottomBar>>); 2] = [
            (BottomZoneKey::Start, Box::new(BottomStartZone::default())),
            (BottomZoneKey::End, Box::new(BottomEndZone::from(secrets))),
        ];
        Self {
            zones: BTreeMap::from(zones),
        }
    }
}

impl Index<BottomZoneKey> for BottomBar {
    type Output = dyn BarZone<BottomBar>;

    fn index(&self, key: BottomZoneKey) -> &Self::Output {
        self.zones[&key].as_ref()
    }
}

impl Display for BottomBar {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Bottom")
    }
}

impl PanelNode for BottomBar {
    type ChildKey = BottomZoneKey;
    type Child = dyn BarZone<BottomBar>;
    type ChildMessage = BottomBarMessage;
    type ChildInput<'parent> = BarInput<'parent>;
    type Message = BottomBarMessage;

    fn child_keys(&self) -> impl Iterator<Item = BottomZoneKey> {
        self.zones.keys().copied()
    }
}

impl BarNode for BottomBar {
    type MenuPath = BottomMenuPath;

    fn message_route(message: &BottomBarMessage) -> BarMessageRoute<BottomZoneKey> {
        match message {
            BottomBarMessage::Start(_) => BarMessageRoute::Zone(BottomZoneKey::Start),
            BottomBarMessage::End(_) => BarMessageRoute::Zone(BottomZoneKey::End),
            BottomBarMessage::Shared(_) => BarMessageRoute::EveryZone,
        }
    }

    fn zones_mut(&mut self) -> &mut BTreeMap<BottomZoneKey, Box<dyn BarZone<BottomBar>>> {
        &mut self.zones
    }
}
