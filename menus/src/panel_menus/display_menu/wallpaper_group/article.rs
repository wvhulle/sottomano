use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::simple_icons::SimpleIcon,
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::wallpaper_place_article::unsplash_photo_article::{
    ArticleSummary, PlaceArticle, WikipediaArticle,
};
use sottomano_toml_config::Config;

use super::{WallpaperGroup, WallpaperMessage, wallpaper_lookup::Lookup};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_node::{Held, Indicator, PanelNode, Presence},
};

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

pub struct WallpaperArticleLink<'model> {
    pub wallpaper: &'model WallpaperGroup,
}

impl<'model> PanelNode<'model> for WallpaperArticleLink<'model> {
    type Message = WallpaperMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Wallpaper article")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(SimpleIcon::Wikipedia.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let lookup = &self.wallpaper.lookup;
        let Some(WallpaperArticle::Found(article)) = lookup.get().map(|found| &found.article)
        else {
            return Vec::new();
        };
        lookup.hover_card_with(article.hover_card())
    }
}

impl<'model> Indicator<'model> for WallpaperArticleLink<'model> {
    type Reading = Lookup;

    fn reading(&self) -> Held<'model, Lookup> {
        Held::from(&self.wallpaper.lookup).unlisted_while_absent()
    }

    fn listed(&self, lookup: &'model Lookup) -> Presence {
        match lookup.article {
            WallpaperArticle::Found(_) => Presence::Listed,
            WallpaperArticle::Unmatched => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        lookup: &'model Lookup,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match &lookup.article {
                WallpaperArticle::Found(article) if !article.title.is_empty() => {
                    ReadoutLabel::Labeled(article.title.clone())
                }
                WallpaperArticle::Found(_) | WallpaperArticle::Unmatched => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }
}
