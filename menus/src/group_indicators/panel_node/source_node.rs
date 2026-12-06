use iced::Subscription;
use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_identity::NodeName};
use sottomano_toml_config::Config;

use super::{DynPanelNode, ErasedNode};
use crate::{
    group_indicators::indicator_drawing::NodeIcon, panel_menus::menu_routing::PanelMenusMessage,
};

pub struct SharedSource<Subscribe> {
    pub name: &'static str,
    pub subscribe: Subscribe,
}

impl<'model, Subscribe: Fn() -> Subscription<PanelMenusMessage> + 'model> SharedSource<Subscribe> {
    #[must_use]
    pub fn listed(name: &'static str, subscribe: Subscribe) -> ErasedNode<'model> {
        ErasedNode::Source(Box::new(SharedSource { name, subscribe }))
    }
}

impl<'model, Subscribe: Fn() -> Subscription<PanelMenusMessage> + 'model> DynPanelNode<'model>
    for SharedSource<Subscribe>
{
    fn name(&self) -> NodeName {
        NodeName::fixed(self.name)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Absent
    }

    fn source(&self, _config: &Config) -> Subscription<PanelMenusMessage> {
        (self.subscribe)()
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        Vec::new()
    }
}
