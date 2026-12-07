use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::wallpaper_place_article::unsplash_photo_article::{
    PhotoCaption, PhotoCredit, Wallpaper,
};
use sottomano_toml_config::Config;

use super::wallpaper_lookup::Lookup;
use crate::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub(super) const WALLPAPER_PHOTO_NAME: &str = "Wallpaper photo";

#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    pub(super) file_name: String,
    photographer: PhotoCredit,
    caption: PhotoCaption,
    url: String,
}

impl Photo {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        let photo = Section::new(
            "Photo",
            dictionary_table(
                [
                    Some(LabeledValue::new("File", self.file_name.as_str())),
                    match &self.photographer {
                        PhotoCredit::Photographer(photographer) => {
                            Some(LabeledValue::new("Photographer", photographer.as_str()))
                        }
                        PhotoCredit::Uncredited => None,
                    },
                    Some(LabeledValue::new(
                        "Unsplash",
                        ValueCell::BrandedLink {
                            label: "photo page".to_owned(),
                            url: self.url.clone(),
                            glyph: SimpleIcon::Unsplash.into(),
                        },
                    )),
                ]
                .into_iter()
                .flatten(),
            ),
        );
        match &self.caption {
            PhotoCaption::Described(caption) => vec![
                photo,
                Section::new(
                    "Caption",
                    dictionary_table([LabeledValue::new(" ", caption.as_str())]),
                ),
            ],
            PhotoCaption::Undescribed => vec![photo],
        }
    }
}

impl From<&Wallpaper> for Photo {
    fn from(wallpaper: &Wallpaper) -> Self {
        Self {
            file_name: wallpaper.file_name.clone(),
            photographer: wallpaper.photographer.clone(),
            caption: wallpaper.caption.clone(),
            url: wallpaper.photo_url.clone(),
        }
    }
}

pub struct WallpaperPhoto {
    pub state: IndicatorState,
}

impl WallpaperPhoto {}

impl PanelNode for WallpaperPhoto {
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
                .view(config, |found| match &found.photo.photographer {
                    PhotoCredit::Photographer(photographer) if !photographer.is_empty() => {
                        panel_text(&config.theme.font, photographer.clone()).into()
                    }
                    PhotoCredit::Photographer(_) | PhotoCredit::Uncredited => Space::new().into(),
                })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(SimpleIcon::Unsplash).view(config.theme.font.icon_size_px, text_color)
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

impl CardedNode for WallpaperPhoto {
    fn name(&self) -> NodeName {
        NodeName::fixed(WALLPAPER_PHOTO_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let lookup = from_parent;
        let sections = 'sections: {
            let Some(found) = lookup.get() else {
                break 'sections Vec::new();
            };
            lookup.hover_card_with(found.photo.hover_card())
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
