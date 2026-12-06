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
    PhotoCaption, PhotoCredit, Wallpaper,
};
use sottomano_toml_config::Config;

use super::{WallpaperGroup, WallpaperMessage, wallpaper_lookup::Lookup};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_node::{Held, Indicator, PanelNode},
};

#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    pub(super) file_name: String,
    photographer: PhotoCredit,
    caption: PhotoCaption,
    url: String,
}

impl Photo {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![
            Section::new(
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
            ),
            Section::new(
                "Caption",
                dictionary_table(match &self.caption {
                    PhotoCaption::Described(caption) => {
                        Some(LabeledValue::new(" ", caption.as_str()))
                    }
                    PhotoCaption::Undescribed => None,
                }),
            ),
        ]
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

pub struct WallpaperPhoto<'model> {
    pub wallpaper: &'model WallpaperGroup,
}

impl<'model> PanelNode<'model> for WallpaperPhoto<'model> {
    type Message = WallpaperMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Wallpaper photo")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(SimpleIcon::Unsplash.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let lookup = &self.wallpaper.lookup;
        let Some(found) = lookup.get() else {
            return Vec::new();
        };
        lookup.hover_card_with(found.photo.hover_card())
    }
}

impl<'model> Indicator<'model> for WallpaperPhoto<'model> {
    type Reading = Lookup;

    fn reading(&self) -> Held<'model, Lookup> {
        Held::from(&self.wallpaper.lookup).unlisted_while_absent()
    }

    fn readout(
        &self,
        lookup: &'model Lookup,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match &lookup.photo.photographer {
                PhotoCredit::Photographer(text) if !text.is_empty() => {
                    ReadoutLabel::Labeled(text.clone())
                }
                PhotoCredit::Photographer(_) | PhotoCredit::Uncredited => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }
}
