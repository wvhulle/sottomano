use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::{HoverCard, SectionSource},
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use super::{
    BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode, source_node::SourceNode,
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct RowNode<'model> {
    pub(crate) group: IndicatorGroupIdentity,
    pub(crate) group_title: IndicatorGroupTitle,
    pub(crate) indicator: GroupIndicator<'model>,
    pub(crate) config: &'model Config,
    pub(crate) group_menus: &'model GroupMenuState,
}

impl<'model> PanelNode<'model> for RowNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group))
    }

    fn liveness(&self) -> Liveness {
        self.indicator.node_liveness(&self.group, self.group_menus)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        (self.indicator.row_sources)(self.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator.node_alerts(&self.group, self.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let config = self.config;
        (self.indicator.card)(clock)
            .into_iter()
            .filter_map(|section| match section.source {
                SectionSource::Snapshot { source_name, .. } => Some(source_name),
                SectionSource::Local => None,
            })
            .map(|source_name| {
                let section_sources = std::rc::Rc::clone(&self.indicator.section_sources);
                Box::new(SourceNode {
                    key: NodeKey::Source {
                        owner: Box::new(self.key()),
                        source: source_name,
                    },
                    liveness: Liveness::Closed,
                    subscribe: move || section_sources(source_name, config),
                }) as BoxedNode<'model>
            })
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group,
            &self.group_title,
            self.group_menus,
            &[],
            clock,
        )
    }

    fn refresh(&self) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        self.indicator.node_view(
            &self.group,
            self.config,
            self.group_menus,
            placement,
            clock,
        )
    }
}
