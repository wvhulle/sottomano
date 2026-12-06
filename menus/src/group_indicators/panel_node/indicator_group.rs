use std::rc::Rc;

use iced::{Subscription, mouse::ScrollDelta};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{Gesture, MouseGesture},
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_toml_config::Config;

use super::{DynGroup, DynIndicator, DynPanelNode, ErasedNode, PanelNode};
use crate::{
    group_indicators::{group_events::HandleScrollForwarding, indicator_drawing::NodeIcon},
    panel_menus::menu_routing::PanelMenusMessage,
};

pub enum GroupScroll<'model, Interaction> {
    NotForwarded,
    Forwarded {
        does: &'static str,
        on_scroll: Rc<dyn Fn(ScrollDelta) -> Interaction + 'model>,
    },
}

pub trait IndicatorGroup<'model>: PanelNode<'model> {
    type Headline: Into<Box<dyn DynIndicator<'model> + 'model>>;

    fn identity(&self) -> IndicatorGroupIdentity;

    fn headline(&self) -> Self::Headline;

    fn scroll(&self) -> GroupScroll<'model, Self::Interaction> {
        GroupScroll::NotForwarded
    }
}

pub struct ErasedGroup<Node>(pub Node);

impl<'model, Node: IndicatorGroup<'model> + 'model> From<ErasedGroup<Node>> for ErasedNode<'model> {
    fn from(group: ErasedGroup<Node>) -> Self {
        ErasedNode::Group(Box::new(group))
    }
}

impl<'model, Node: IndicatorGroup<'model> + 'model> DynPanelNode<'model> for ErasedGroup<Node> {
    fn name(&self) -> NodeName {
        self.0.name()
    }

    fn icon(&self, config: &Config) -> NodeIcon {
        match self.0.icon(config) {
            NodeIcon::Absent => self.headline().icon(config),
            group_icon @ (NodeIcon::Glyph(_) | NodeIcon::Image(_)) => group_icon,
        }
    }

    fn source(&self, config: &Config) -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            self.0.source(config).map(Into::into),
            self.headline().source(config),
        ])
    }

    fn children(&self, config: &'model Config, clock: Clock) -> Vec<ErasedNode<'model>> {
        self.0
            .children(config, clock)
            .into_iter()
            .map(Into::into)
            .collect()
    }
}

impl<'model, Node: IndicatorGroup<'model> + 'model> DynGroup<'model> for ErasedGroup<Node> {
    fn identity(&self) -> IndicatorGroupIdentity {
        self.0.identity()
    }

    fn headline(&self) -> Box<dyn DynIndicator<'model> + 'model> {
        self.0.headline().into()
    }

    fn scroll(&self) -> HandleScrollForwarding<'model> {
        match self.0.scroll() {
            GroupScroll::NotForwarded => HandleScrollForwarding::NotForwarded,
            GroupScroll::Forwarded { does, on_scroll } => {
                HandleScrollForwarding::Forwarded(Gesture::new(
                    MouseGesture::Scroll,
                    does,
                    Rc::new(move |delta| on_scroll(delta).into()),
                ))
            }
        }
    }
}
