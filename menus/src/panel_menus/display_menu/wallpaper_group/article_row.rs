use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::simple_icons::SimpleIcon,
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
};
use sottomano_system_readings::wallpaper_place_article::unsplash_photo_article::{
    ArticleSummary, PlaceArticle, WikipediaArticle,
};

use super::WallpaperGroup;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        display_menu::wallpaper_group::WallpaperGroupNode, menu_routing::PanelMenusMessage,
    },
};

#[derive(Debug, Clone, PartialEq)]
pub struct Article {
    title: String,
    url: String,
    summary: ArticleSummary,
}

impl Article {
    pub(super) fn indicator(&self) -> GroupIndicator<'_> {
        GroupIndicator::glyph_only("Wallpaper article", SimpleIcon::Wikipedia.into())
            .with_readout(IndicatorReadout {
                label: match Some(&self.title) {
                    Some(text) if !text.is_empty() => ReadoutLabel::Labeled(text.clone()),
                    Some(_) | None => ReadoutLabel::Unlabeled,
                },
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![
            Section::new(
                "Wikipedia",
                dictionary_table([LabeledValue::new(
                    "Article",
                    ValueCell::BrandedLink {
                        label: self.title.clone(),
                        url: self.url.clone(),
                        glyph: SimpleIcon::Wikipedia.into(),
                    },
                )]),
            ),
            Section::new(
                "Summary",
                dictionary_table(match &self.summary {
                    ArticleSummary::Extract(summary) => {
                        Some(LabeledValue::new(" ", summary.as_str()))
                    }
                    ArticleSummary::Unextracted => None,
                }),
            ),
        ]
    }
}

impl From<&WikipediaArticle> for Article {
    fn from(article: &WikipediaArticle) -> Self {
        Self {
            title: article.title.clone(),
            url: article.url.clone(),
            summary: article.summary.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WallpaperArticle {
    Found(Article),
    Unmatched,
}

impl From<&PlaceArticle> for WallpaperArticle {
    fn from(place_article: &PlaceArticle) -> Self {
        match place_article {
            PlaceArticle::Found(article) => WallpaperArticle::Found(Article::from(article)),
            PlaceArticle::Unmatched => WallpaperArticle::Unmatched,
        }
    }
}

impl WallpaperGroup {
    pub(super) fn article_rows(&self) -> Vec<GroupIndicator<'_>> {
        let Some(lookup) = self.lookup.get() else {
            return Vec::new();
        };
        let WallpaperArticle::Found(article) = &lookup.article else {
            return Vec::new();
        };
        vec![article.indicator().with_hover_card(Box::new(move |_| {
            self.lookup.hover_card_with(article.hover_card())
        }))]
    }
}

pub struct ArticleRow<'model> {
    pub group: WallpaperGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for ArticleRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
