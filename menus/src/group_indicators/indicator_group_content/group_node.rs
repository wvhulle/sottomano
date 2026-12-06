use std::rc::Rc;

use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::{HoverCard, SectionSource},
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use super::{GroupEvent, IndicatorGroupContent, RowsBuilder};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
            row_node::RowNode, source_node::SourceNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct GroupNode<'model> {
    content: IndicatorGroupContent<'model>,
    config: &'model Config,
    group_menus: &'model GroupMenuState,
}

fn boxed_row_nodes<'model>(
    rows: &RowsBuilder<'model>,
    group: &IndicatorGroupIdentity,
    group_title: &IndicatorGroupTitle,
    config: &'model Config,
    group_menus: &'model GroupMenuState,
) -> Vec<BoxedNode<'model>> {
    rows()
        .into_iter()
        .map(|indicator| {
            Box::new(RowNode {
                group: group.clone(),
                group_title: group_title.clone(),
                indicator,
                config,
                group_menus,
            }) as BoxedNode<'model>
        })
        .collect()
}

impl<'model> GroupNode<'model> {
    #[must_use]
    pub fn new(
        content: IndicatorGroupContent<'model>,
        config: &'model Config,
        group_menus: &'model GroupMenuState,
    ) -> Self {
        Self {
            content,
            config,
            group_menus,
        }
    }
}

impl<'model> PanelNode<'model> for GroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.content.header.group_identity.clone())
    }

    fn liveness(&self) -> Liveness {
        self.group_menus.liveness(&self.key())
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            (self.content.own_sources)(self.config),
            (self.content.header.headline_indicator.row_sources)(self.config),
        ])
    }

    fn alerts(&self, _clock: Clock) -> NodeAlerts {
        self.content.header.node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let config = self.config;
        let header = &self.content.header;
        let shared_row_sources = Rc::clone(&self.content.row_sources);
        let shared_source: BoxedNode<'model> = Box::new(SourceNode {
            key: NodeKey::Source {
                owner: Box::new(self.key()),
                source: "shared row readings",
            },
            liveness: Liveness::Pinned,
            subscribe: move || shared_row_sources(config),
        });
        let headline_card_sources: Vec<BoxedNode<'model>> =
            match self.group_menus.hovered_headline(&header.group_identity) {
                NodeOpening::Opened => (header.headline_indicator.card)(clock)
                    .into_iter()
                    .filter_map(|section| match section.source {
                        SectionSource::Snapshot { source_name, .. } => Some(source_name),
                        SectionSource::Local => None,
                    })
                    .map(|source_name| {
                        let section_sources = Rc::clone(&header.headline_indicator.section_sources);
                        Box::new(SourceNode {
                            key: NodeKey::Source {
                                owner: Box::new(self.key()),
                                source: source_name,
                            },
                            liveness: Liveness::Pinned,
                            subscribe: move || section_sources(source_name, config),
                        }) as BoxedNode<'model>
                    })
                    .collect(),
                NodeOpening::Closed => Vec::new(),
            };
        boxed_row_nodes(
            &self.content.rows,
            &header.group_identity,
            &header.group_title,
            config,
            self.group_menus,
        )
        .into_iter()
        .chain([shared_source])
        .chain(headline_card_sources)
        .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.content.header.node_hover_card(self.group_menus, clock)
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.content.header.headline_indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let config = self.config;
        let group_menus = self.group_menus;
        let IndicatorGroupContent { header, rows, .. } = self.content;
        let group = header.group_identity.clone();
        let group_title = header.group_title.clone();
        header.node_view(
            move || boxed_row_nodes(&rows, &group, &group_title, config, group_menus),
            config,
            group_menus,
            placement,
            clock,
        )
    }
}
