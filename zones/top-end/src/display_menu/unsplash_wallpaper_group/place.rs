use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    wallpaper_place_article::unsplash_photo_article::{PhotoPlaceName, PhotoPosition, Wallpaper},
};
use sottomano_toml_config::Config;

use super::{UnsplashWallpaperGroup, WallpaperInput, wallpaper_lookup::WallpaperLookupSource};

const WALLPAPER_PLACE_NAME: &str = "Wallpaper place";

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
    pub state: ChildState,
    pub sections: BTreeMap<PlaceSection, SectionNode<WallpaperPlaceName>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlaceSection {
    Place,
}

impl Default for WallpaperPlaceName {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                PlaceSection::Place,
                SectionNode::<WallpaperPlaceName>::listed(
                    WallpaperLookupSource::NAME,
                    |_node, input, _config, _clock| {
                        input.lookup.section(|found| match &found.place {
                            WallpaperPlace::Named(place) => SectionBody::from(place),
                            WallpaperPlace::Unnamed => SectionBody {
                                caption: Caption::Uncaptioned,
                                content: SectionContent::Paragraph(
                                    "the photo names no place".into(),
                                ),
                            },
                        })
                    },
                ),
            )]),
        }
    }
}

impl Display for WallpaperPlaceName {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(WALLPAPER_PLACE_NAME)
    }
}

impl Index<PlaceSection> for WallpaperPlaceName {
    type Output = SectionNode<WallpaperPlaceName>;

    fn index(&self, section: PlaceSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for WallpaperPlaceName {
    type ChildKey = PlaceSection;
    type Child = SectionNode<WallpaperPlaceName>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WallpaperInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = PlaceSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<UnsplashWallpaperGroup> for WallpaperPlaceName {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WallpaperInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(input.lookup)
            .unlisted_while_missing()
            .presence(|found| match found.place {
                WallpaperPlace::Named(_) => Presence::Listed,
                WallpaperPlace::Unnamed => Presence::Unlisted,
            })
    }

    fn icon<'node>(
        &'node self,
        _input: WallpaperInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Infallible> {
        IconGlyph::from(Phosphor::MapPin(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: WallpaperInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(NodeValue::from(input.lookup).unlisted_while_missing().view(
            config,
            |found| match &found.place {
                WallpaperPlace::Named(place) if !place.name.is_empty() => {
                    panel_text(&config.theme.font, place.name.clone()).into()
                }
                WallpaperPlace::Named(_) | WallpaperPlace::Unnamed => Space::new().into(),
            },
        ))
    }
}
