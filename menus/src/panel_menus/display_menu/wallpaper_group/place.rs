use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::wallpaper_place_article::unsplash_photo_article::{
    PhotoPlaceName, PhotoPosition, Wallpaper,
};
use sottomano_toml_config::Config;

use super::{WallpaperGroup, WallpaperMessage, wallpaper_lookup::Lookup};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_node::{Held, Indicator, PanelNode, Presence},
};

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

pub struct WallpaperPlaceName<'model> {
    pub wallpaper: &'model WallpaperGroup,
}

impl<'model> PanelNode<'model> for WallpaperPlaceName<'model> {
    type Message = WallpaperMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Wallpaper place")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::MapPin(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let lookup = &self.wallpaper.lookup;
        let Some(WallpaperPlace::Named(place)) = lookup.get().map(|found| &found.place) else {
            return Vec::new();
        };
        lookup.hover_card_with(place.hover_card())
    }
}

impl<'model> Indicator<'model> for WallpaperPlaceName<'model> {
    type Reading = Lookup;

    fn reading(&self) -> Held<'model, Lookup> {
        Held::from(&self.wallpaper.lookup).unlisted_while_absent()
    }

    fn listed(&self, lookup: &'model Lookup) -> Presence {
        match lookup.place {
            WallpaperPlace::Named(_) => Presence::Listed,
            WallpaperPlace::Unnamed => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        lookup: &'model Lookup,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match &lookup.place {
                WallpaperPlace::Named(place) if !place.name.is_empty() => {
                    ReadoutLabel::Labeled(place.name.clone())
                }
                WallpaperPlace::Named(_) | WallpaperPlace::Unnamed => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }
}
