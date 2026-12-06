use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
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

use super::{WallpaperRowInput, wallpaper_lookup::Lookup};
use crate::group_indicators::{
    node_tree::{
        IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode,
        Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub(super) const WALLPAPER_PLACE_NAME: &str = "Wallpaper place";

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    name: String,
    position: PhotoPosition,
}

impl Place {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        let located_position = match self.position {
            PhotoPosition::Located(position) => Some(position),
            PhotoPosition::Unlocated => None,
        };
        let coordinates = located_position.into_iter().flat_map(|position| {
            [
                LabeledValue::new("Latitude", Quantity::angle(position.latitude).decimals(5)),
                LabeledValue::new("Longitude", Quantity::angle(position.longitude).decimals(5)),
            ]
        });
        vec![Section::new(
            "Location",
            dictionary_table(
                [LabeledValue::new("Where", self.name.as_str())]
                    .into_iter()
                    .chain(coordinates),
            ),
        )]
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

impl WallpaperPlaceName {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(WALLPAPER_PLACE_NAME)
    }

    pub fn presence(&self, lookup: &SubscribedSnapshot<Lookup>) -> Presence {
        match NodeValue::from(lookup).unlisted_while_missing() {
            NodeValue::Fresh(found) | NodeValue::Stale(found) => match found.place {
                WallpaperPlace::Named(_) => Presence::Listed,
                WallpaperPlace::Unnamed => Presence::Unlisted,
            },
            NodeValue::Missing(cause) => cause.presence,
            NodeValue::Valueless => Presence::Listed,
        }
    }

    pub fn sections(&self, lookup: &SubscribedSnapshot<Lookup>) -> Vec<Section> {
        let Some(WallpaperPlace::Named(place)) = lookup.get().map(|found| &found.place) else {
            return Vec::new();
        };
        lookup.hover_card_with(place.hover_card())
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::MapPin(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        &self,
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
}

impl PanelNode for WallpaperPlaceName {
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
