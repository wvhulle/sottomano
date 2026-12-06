use iced::{Element, Subscription, widget::Space};
use sottomano_surfaces::background_runtime::clock::Clock;

use super::{Liveness, NodeKey, NodePlacement, PanelNode};
use crate::{
    group_indicators::indicator_group_content::GroupEvent,
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct SourceNode<Subscribe> {
    pub key: NodeKey,
    pub liveness: Liveness,
    pub subscribe: Subscribe,
}

impl<'model, Subscribe: Fn() -> Subscription<PanelMenusMessage> + 'model> PanelNode<'model>
    for SourceNode<Subscribe>
{
    fn key(&self) -> NodeKey {
        self.key.clone()
    }

    fn liveness(&self) -> Liveness {
        self.liveness
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        (self.subscribe)()
    }

    fn view(
        self: Box<Self>,
        _placement: NodePlacement,
        _clock: Clock,
    ) -> Element<'model, GroupEvent> {
        Space::new().into()
    }
}
