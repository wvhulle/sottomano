use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter, Result as FmtResult},
    future::ready,
    ops::Index,
    path::PathBuf,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use futures_rx::RxExt;
use iced::{
    Element,
    futures::{Stream, StreamExt, stream},
    widget::Space,
};
use sottomano_app_integration::finished_commands::{self};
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
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
};
use sottomano_system_readings::{
    ReadCadence, Source, SourcePresence,
    backing_service_availability::Availability,
    network_connectivity::{
        internet_connectivity_gate, internet_connectivity_gate::InternetUnreachable,
    },
    secret_file_reads::AuthenticatedFetchError,
    source_loops::nested_gate,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    wallpaper_place_article::{
        self, DisplayedWallpaper,
        unsplash_photo_article::{self, Wallpaper},
    },
};
use sottomano_toml_config::Config;

use super::{UnsplashWallpaperGroup, WallpaperInput};
use crate::display_menu::unsplash_wallpaper_group::{
    article::WallpaperArticle, photo_credit::Photo, place::WallpaperPlace,
};

const WALLPAPER_LOOKUP_NAME: &str = "Wallpaper lookup";

#[derive(Debug, Clone, PartialEq)]
pub struct Lookup {
    pub(super) place: WallpaperPlace,
    pub(super) article: WallpaperArticle,
    pub(super) photo: Photo,
}

impl From<&Wallpaper> for Lookup {
    fn from(wallpaper: &Wallpaper) -> Self {
        Self {
            place: WallpaperPlace::from(wallpaper),
            article: WallpaperArticle::from(&wallpaper.article),
            photo: Photo::from(wallpaper),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Failure {
    DaemonAbsent,
    NoImageFile,
    NotUnsplashPhoto,
    Query(finished_commands::Error),
    Resolve(AuthenticatedFetchError),
    Offline(InternetUnreachable),
}

impl Display for Failure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            Failure::DaemonAbsent => write!(formatter, "the awww wallpaper daemon is not running"),
            Failure::NoImageFile => write!(formatter, "the wallpaper is not an image file"),
            Failure::NotUnsplashPhoto => {
                write!(
                    formatter,
                    "the wallpaper file name has no Unsplash photo id"
                )
            }
            Failure::Query(error) => write!(formatter, "awww: {error}"),
            Failure::Resolve(error) => write!(formatter, "{error}"),
            Failure::Offline(reason) => write!(formatter, "{reason}"),
        }
    }
}

impl From<InternetUnreachable> for Failure {
    fn from(reason: InternetUnreachable) -> Self {
        Failure::Offline(reason)
    }
}

#[derive(Debug, Clone, Hash)]
pub struct WallpaperLookupSource {
    pub system_bus: SystemBus,
    pub key_file: PathBuf,
}

impl Source for WallpaperLookupSource {
    type Value = Lookup;
    type SourceError = Failure;

    const NAME: &'static str = "Wallpaper lookup";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus = self.system_bus.clone();
        nested_gate(
            stream::once(ready(wallpaper_place_article::daemon_availability())).map(
                |availability| match availability {
                    Availability::Available => Ok(()),
                    Availability::Unavailable => Err(Failure::DaemonAbsent),
                },
            ),
            move || {
                internet_connectivity_gate::online_gate(system_bus.clone())
                    .map(|access| access.map_err(Failure::from))
            },
        )
    }

    fn read_values(self) -> impl Stream<Item = Result<Lookup, Self::SourceError>> + Send + 'static {
        let unsplash_key = self.key_file;
        wallpaper_place_article::displayed()
            .distinct_until_changed()
            .flat_map(move |displayed| displayed_lookups(displayed, unsplash_key.clone()))
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

fn displayed_lookups(
    displayed: Result<DisplayedWallpaper, finished_commands::Error>,
    unsplash_key: PathBuf,
) -> impl Stream<Item = Result<Lookup, Failure>> + Send {
    let credited_photo = match displayed {
        Err(failure) => Err(Err(Failure::Query(failure))),
        Ok(DisplayedWallpaper::NoImageFile) => Err(Err(Failure::NoImageFile)),
        Ok(DisplayedWallpaper::ImageFile(path)) => wallpaper_place_article::photo_id(&path)
            .map(|id| (path, id))
            .ok_or(Err(Failure::NotUnsplashPhoto)),
    };
    match credited_photo {
        Err(settled) => stream::iter([settled]).left_stream(),
        Ok((path, id)) => {
            let unresolved = Lookup::from(&unsplash_photo_article::unresolved(&path, &id));
            let resolved = async move {
                unsplash_photo_article::resolve(path, id, &unsplash_key)
                    .await
                    .map(|wallpaper| Lookup::from(&wallpaper))
                    .map_err(Failure::Resolve)
            };
            stream::iter([Ok(unresolved)])
                .chain(stream::once(resolved))
                .right_stream()
        }
    }
}

impl From<&Lookup> for SectionBody {
    fn from(lookup: &Lookup) -> Self {
        SectionBody::from(dictionary_table([LabeledValue::new(
            "File",
            lookup.photo.file_name.clone(),
        )]))
    }
}

pub struct WallpaperLookup {
    pub state: ChildState,
    pub sections: BTreeMap<LookupSection, SectionNode<WallpaperLookup>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LookupSection {
    File,
}

impl Default for WallpaperLookup {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                LookupSection::File,
                SectionNode::<WallpaperLookup>::listed(
                    WallpaperLookupSource::NAME,
                    |_node, input, _config, _clock| {
                        input.lookup.section(|found| SectionBody::from(found))
                    },
                ),
            )]),
        }
    }
}

impl Display for WallpaperLookup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(WALLPAPER_LOOKUP_NAME)
    }
}

impl Index<LookupSection> for WallpaperLookup {
    type Output = SectionNode<WallpaperLookup>;

    fn index(&self, section: LookupSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for WallpaperLookup {
    type ChildKey = LookupSection;
    type Child = SectionNode<WallpaperLookup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WallpaperInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = LookupSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<UnsplashWallpaperGroup> for WallpaperLookup {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WallpaperInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(input.lookup).presence(|_found| Presence::Listed)
    }

    fn icon<'node>(
        &'node self,
        _input: WallpaperInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Infallible> {
        IconGlyph::from(Phosphor::Image(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: WallpaperInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(
            NodeValue::from(input.lookup).view(config, |_found| Space::new().into()),
        )
    }
}

impl From<Failure> for SourcePresence {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::DaemonAbsent | Failure::NoImageFile | Failure::NotUnsplashPhoto => {
                SourcePresence::Absent
            }
            Failure::Query(_) | Failure::Resolve(_) | Failure::Offline(_) => {
                SourcePresence::Present
            }
        }
    }
}
