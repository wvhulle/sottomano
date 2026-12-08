use std::iter::once;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::wallpaper_place_article::unsplash_photo_article::{
    ArticleSummary, PlaceArticle, WikipediaArticle,
};
use sottomano_toml_config::Config;

use super::wallpaper_lookup::Lookup;

pub(super) const WALLPAPER_ARTICLE_NAME: &str = "Wallpaper article";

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
    pub state: IndicatorState,
}

impl WallpaperArticleLink {}

impl PanelNode for WallpaperArticleLink {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent SubscribedSnapshot<Lookup>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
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

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(SimpleIcon::Wikipedia).view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for WallpaperArticleLink {
    fn name(&self) -> NodeName {
        NodeName::fixed(WALLPAPER_ARTICLE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let lookup = from_parent;
        let sections = [lookup.section(|found| match &found.article {
            WallpaperArticle::Found(article) => SectionBody::from(article),
            WallpaperArticle::Unmatched => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("no Wikipedia article matches the place".into()),
            },
        })];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
