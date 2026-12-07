use std::{
    fmt::{Display, Formatter, Result as FmtResult},
    path::PathBuf,
};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use futures_rx::RxExt;
use iced::{
    Element,
    futures::{Stream, StreamExt, stream},
    widget::Space,
};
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
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource, SourcePresence,
    backing_service_availability::AvailabilityStreams,
    delivery_cadence_drivers::DeliveryCadence,
    network_connectivity::internet_connectivity_gate,
    secret_file_reads::AuthenticatedFetchError,
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        shell_command_output,
    },
    wallpaper_place_article::{
        self, DisplayedWallpaper,
        unsplash_photo_article::{self, Wallpaper},
    },
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        node_tree::{
            HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage,
            NodeValue, PanelItem, PanelNode, PlacedReading,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
    top_end_zone::display_menu::wallpaper_group::{
        article::WallpaperArticle, photo_credit::Photo, place::WallpaperPlace,
    },
};

pub(super) const WALLPAPER_LOOKUP_NAME: &str = "Wallpaper lookup";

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
    Query(shell_command_output::Error),
    Resolve(AuthenticatedFetchError),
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
        }
    }
}

impl SnapshotSource for Lookup {
    type Error = Failure;
    type StreamInputs = OnBus<SystemBus, PathBuf>;

    const NAME: &'static str = "Wallpaper lookup";

    fn snapshot_stream(
        OnBus {
            bus: system_bus,
            inputs: unsplash_key,
        }: Self::StreamInputs,
    ) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        stream::once(wallpaper_place_article::daemon_availability()).while_available(
            move || {
                let unsplash_key = unsplash_key.clone();
                internet_connectivity_gate::while_online(system_bus.clone(), move || {
                    let unsplash_key = unsplash_key.clone();
                    wallpaper_place_article::displayed()
                        .distinct_until_changed()
                        .flat_map(move |displayed| {
                            displayed_lookups(displayed, unsplash_key.clone())
                        })
                })
            },
            || Err(Failure::DaemonAbsent),
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}

fn displayed_lookups(
    displayed: Result<DisplayedWallpaper, shell_command_output::Error>,
    unsplash_key: PathBuf,
) -> impl Stream<Item = SnapshotFetch<Lookup>> + Send {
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

impl Lookup {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Photo",
            dictionary_table([LabeledValue::new("File", self.photo.file_name.clone())]),
        )]
    }
}

pub struct WallpaperLookup {
    pub state: IndicatorState,
}

impl PanelNode for WallpaperLookup {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, SubscribedSnapshot<Lookup>>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, SubscribedSnapshot<Lookup>>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            lookup: &'node SubscribedSnapshot<Lookup>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(lookup).view(config, |_| Space::new().into())
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Image(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for WallpaperLookup {
    type CardInput<'input> = PlacedReading<'input, SubscribedSnapshot<Lookup>>;

    fn name(&self) -> NodeName {
        NodeName::fixed(WALLPAPER_LOOKUP_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let lookup = input.reading;
        let sections = { lookup.sections_described_by(Lookup::hover_card) };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}

impl From<Failure> for SourcePresence {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::DaemonAbsent | Failure::NoImageFile | Failure::NotUnsplashPhoto => {
                SourcePresence::Absent
            }
            Failure::Query(_) | Failure::Resolve(_) => SourcePresence::Present,
        }
    }
}
