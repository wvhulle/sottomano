use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    wallpaper_place_article::unsplash_photo_article::{
        ArticleSummary, PlaceArticle, WikipediaArticle,
    },
};
use sottomano_toml_config::Config;

use super::{UnsplashWallpaperGroup, WallpaperInput, wallpaper_lookup::WallpaperLookupSource};

const WALLPAPER_ARTICLE_NAME: &str = "Wallpaper article";

#[derive(Debug, Clone, PartialEq)]
pub struct Article {
    title: String,
    url: String,
    summary: ArticleSummary,
}

impl From<&Article> for SectionBody {
    fn from(article: &Article) -> Self {
        let summary_row = match &article.summary {
            ArticleSummary::Extract(summary) => {
                Some(LabeledValue::new("Summary", summary.as_str()))
            }
            ArticleSummary::Unextracted => None,
        };
        SectionBody::from(dictionary_table(
            once(LabeledValue::new(
                "Article",
                ValueCell::BrandedLink {
                    label: article.title.clone(),
                    url: article.url.clone(),
                    glyph: SimpleIcon::Wikipedia.into(),
                },
            ))
            .chain(summary_row),
        ))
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
    pub state: ChildState,
    pub sections: BTreeMap<ArticleSection, SectionNode<WallpaperArticleLink>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArticleSection {
    Article,
}

impl Default for WallpaperArticleLink {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                ArticleSection::Article,
                SectionNode::<WallpaperArticleLink>::listed(
                    WallpaperLookupSource::NAME,
                    |_node, input, _config, _clock| {
                        input.lookup.section(|found| match &found.article {
                            WallpaperArticle::Found(article) => SectionBody::from(article),
                            WallpaperArticle::Unmatched => SectionBody {
                                caption: Caption::Uncaptioned,
                                content: SectionContent::Paragraph(
                                    "no Wikipedia article matches the place".into(),
                                ),
                            },
                        })
                    },
                ),
            )]),
        }
    }
}

impl Display for WallpaperArticleLink {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(WALLPAPER_ARTICLE_NAME)
    }
}

impl Index<ArticleSection> for WallpaperArticleLink {
    type Output = SectionNode<WallpaperArticleLink>;

    fn index(&self, section: ArticleSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for WallpaperArticleLink {
    type ChildKey = ArticleSection;
    type Child = SectionNode<WallpaperArticleLink>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WallpaperInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = ArticleSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<UnsplashWallpaperGroup> for WallpaperArticleLink {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WallpaperInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(input.lookup)
            .unlisted_while_missing()
            .presence(|found| match found.article {
                WallpaperArticle::Found(_) => Presence::Listed,
                WallpaperArticle::Unmatched => Presence::Unlisted,
            })
    }

    fn icon<'node>(
        &'node self,
        _input: WallpaperInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Infallible> {
        IconGlyph::from(SimpleIcon::Wikipedia).view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: WallpaperInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(NodeValue::from(input.lookup).unlisted_while_missing().view(
            config,
            |found| match &found.article {
                WallpaperArticle::Found(article) if !article.title.is_empty() => {
                    panel_text(&config.theme.font, article.title.clone()).into()
                }
                WallpaperArticle::Found(_) | WallpaperArticle::Unmatched => Space::new().into(),
            },
        ))
    }
}
