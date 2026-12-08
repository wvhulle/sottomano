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
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::wallpaper_place_article::unsplash_photo_article::{
    PhotoPlaceName, PhotoPosition, Wallpaper,
};
use sottomano_toml_config::Config;

use super::wallpaper_lookup::Lookup;

pub(super) const WALLPAPER_PLACE_NAME: &str = "Wallpaper place";

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    name: String,
    position: PhotoPosition,
}

impl From<&Place> for SectionBody {
    fn from(place: &Place) -> Self {
        let located_position = match place.position {
            PhotoPosition::Located(position) => Some(position),
            PhotoPosition::Unlocated => None,
        };
        let coordinates = located_position.into_iter().flat_map(|position| {
            [
                LabeledValue::new("Latitude", Quantity::angle(position.latitude).decimals(5)),
                LabeledValue::new("Longitude", Quantity::angle(position.longitude).decimals(5)),
            ]
        });
        SectionBody::from(dictionary_table(
            [LabeledValue::new("Where", place.name.as_str())]
                .into_iter()
                .chain(coordinates),
        ))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WallpaperPlace {
    Named(Place),
    Unnamed,
}

impl From<&Wallpaper> for WallpaperPlace {
    fn from(wallpaper: &Wallpaper) -> Self {
        match &wallpaper.place {
            PhotoPlaceName::Named(name) => WallpaperPlace::Named(Place {
                name: name.clone(),
                position: wallpaper.position,
            }),
            PhotoPlaceName::Unnamed => WallpaperPlace::Unnamed,
        }
    }
}

pub struct WallpaperPlaceName {
    pub state: IndicatorState,
}

impl WallpaperPlaceName {}

impl PanelNode for WallpaperPlaceName {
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
                .view(config, |found| match &found.place {
                    WallpaperPlace::Named(place) if !place.name.is_empty() => {
                        panel_text(&config.theme.font, place.name.clone()).into()
                    }
                    WallpaperPlace::Named(_) | WallpaperPlace::Unnamed => Space::new().into(),
                })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::MapPin(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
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

impl CardedNode for WallpaperPlaceName {
    fn name(&self) -> NodeName {
        NodeName::fixed(WALLPAPER_PLACE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let lookup = from_parent;
        let sections = [lookup.section(|found| match &found.place {
            WallpaperPlace::Named(place) => SectionBody::from(place),
            WallpaperPlace::Unnamed => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("the photo names no place".into()),
            },
        })];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
