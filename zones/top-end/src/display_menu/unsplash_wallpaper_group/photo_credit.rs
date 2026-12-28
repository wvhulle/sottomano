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
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    wallpaper_place_article::unsplash_photo_article::{PhotoCaption, PhotoCredit, Wallpaper},
};
use sottomano_toml_config::Config;

use super::{UnsplashWallpaperGroup, WallpaperInput, wallpaper_lookup::WallpaperLookupSource};

const WALLPAPER_PHOTO_NAME: &str = "Wallpaper photo";

#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    pub(super) file_name: String,
    photographer: PhotoCredit,
    caption: PhotoCaption,
    url: String,
}

impl From<&Photo> for SectionBody {
    fn from(photo: &Photo) -> Self {
        let caption_row = match &photo.caption {
            PhotoCaption::Described(caption) => {
                Some(LabeledValue::new("Caption", caption.as_str()))
            }
            PhotoCaption::Undescribed => None,
        };
        SectionBody::from(dictionary_table(
            [
                Some(LabeledValue::new("File", photo.file_name.as_str())),
                match &photo.photographer {
                    PhotoCredit::Photographer(photographer) => {
                        Some(LabeledValue::new("Photographer", photographer.as_str()))
                    }
                    PhotoCredit::Uncredited => None,
                },
                Some(LabeledValue::new(
                    "Unsplash",
                    ValueCell::BrandedLink {
                        label: "photo page".to_owned(),
                        url: photo.url.clone(),
                        glyph: SimpleIcon::Unsplash.into(),
                    },
                )),
            ]
            .into_iter()
            .flatten()
            .chain(caption_row),
        ))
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
    pub state: ChildState,
    pub sections: BTreeMap<PhotoSection, SectionNode<WallpaperPhoto>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhotoSection {
    Photo,
}

impl Default for WallpaperPhoto {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                PhotoSection::Photo,
                SectionNode::<WallpaperPhoto>::listed(
                    WallpaperLookupSource::NAME,
                    |_node, input, _config, _clock| {
                        input
                            .lookup
                            .section(|found| SectionBody::from(&found.photo))
                    },
                ),
            )]),
        }
    }
}

impl Display for WallpaperPhoto {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(WALLPAPER_PHOTO_NAME)
    }
}

impl Index<PhotoSection> for WallpaperPhoto {
    type Output = SectionNode<WallpaperPhoto>;

    fn index(&self, section: PhotoSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for WallpaperPhoto {
    type ChildKey = PhotoSection;
    type Child = SectionNode<WallpaperPhoto>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WallpaperInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = PhotoSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<UnsplashWallpaperGroup> for WallpaperPhoto {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WallpaperInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(input.lookup)
            .unlisted_while_missing()
            .presence(|_found| Presence::Listed)
    }

    fn icon<'node>(
        &'node self,
        _input: WallpaperInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Infallible> {
        IconGlyph::from(SimpleIcon::Unsplash).view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: WallpaperInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(NodeValue::from(input.lookup).unlisted_while_missing().view(
            config,
            |found| match &found.photo.photographer {
                PhotoCredit::Photographer(photographer) if !photographer.is_empty() => {
                    panel_text(&config.theme.font, photographer.clone()).into()
                }
                PhotoCredit::Photographer(_) | PhotoCredit::Uncredited => Space::new().into(),
            },
        ))
    }
}
