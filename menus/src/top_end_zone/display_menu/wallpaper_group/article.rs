use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::wallpaper_place_article::unsplash_photo_article::{
    ArticleSummary, PlaceArticle, WikipediaArticle,
};
use sottomano_toml_config::Config;

use super::{WallpaperRowInput, wallpaper_lookup::Lookup};
use crate::group_indicators::{
    node_tree::{
        IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode,
        Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub(super) const WALLPAPER_ARTICLE_NAME: &str = "Wallpaper article";

#[derive(Debug, Clone, PartialEq)]
pub struct Article {
    title: String,
    url: String,
    summary: ArticleSummary,
}

impl Article {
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

pub struct WallpaperArticleLink {
    pub state: IndicatorState,
}

impl WallpaperArticleLink {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(WALLPAPER_ARTICLE_NAME)
    }

    pub fn presence(&self, lookup: &SubscribedSnapshot<Lookup>) -> Presence {
        match NodeValue::from(lookup).unlisted_while_missing() {
            NodeValue::Fresh(found) | NodeValue::Stale(found) => match found.article {
                WallpaperArticle::Found(_) => Presence::Listed,
                WallpaperArticle::Unmatched => Presence::Unlisted,
            },
            NodeValue::Missing(cause) => cause.presence,
            NodeValue::Valueless => Presence::Listed,
        }
    }

    pub fn sections(&self, lookup: &SubscribedSnapshot<Lookup>) -> Vec<Section> {
        let Some(WallpaperArticle::Found(article)) = lookup.get().map(|found| &found.article)
        else {
            return Vec::new();
        };
        lookup.hover_card_with(article.hover_card())
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(SimpleIcon::Wikipedia).view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        lookup: &'node SubscribedSnapshot<Lookup>,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(lookup)
            .unlisted_while_missing()
            .view(config, |found| match &found.article {
                WallpaperArticle::Found(article) if !article.title.is_empty() => {
                    panel_text(&config.theme.font, article.title.clone()).into()
                }
                WallpaperArticle::Found(_) | WallpaperArticle::Unmatched => Space::new().into(),
            })
    }
}

impl PanelNode for WallpaperArticleLink {
    type Message = NodeStateMessage;
    type Input<'input> = WallpaperRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: WallpaperRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, input.lookup))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input.lookup))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.lookup),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
