use std::{
    fmt::{Display, Formatter, Result as FmtResult},
    path::PathBuf,
};

use futures_rx::RxExt;
use iced::futures::{Stream, StreamExt, stream};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource,
    backing_service_availability::AvailabilityStreams,
    network_connectivity::internet_connectivity_gate,
    secret_file_reads::AuthenticatedFetchError,
    system_protocol_clients::{dbus_desktop_buses::OnBus, shell_command_output},
    wallpaper_place_article::{
        self, DisplayedWallpaper,
        unsplash_photo_article::{self, Wallpaper},
    },
};
use sottomano_toml_config::severity::Severity;

use super::{
    WALLPAPER_GLYPH, WallpaperGroup, article_indicator::WallpaperArticle,
    photo_credit_indicator::Photo, place_indicator::WallpaperPlace,
};
use crate::group_indicators::{
    group_indicator::GroupIndicator, indicator_group_content::IndicatorListing,
};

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
    Query(shell_command_output::Error),
    Resolve(AuthenticatedFetchError),
}

impl Display for Failure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            Failure::Query(error) => write!(formatter, "awww: {error}"),
            Failure::Resolve(error) => write!(formatter, "{error}"),
        }
    }
}

impl SnapshotSource for Lookup {
    type Error = Failure;
    type StreamInputs = OnBus<PathBuf>;

    const NAME: &'static str = "Wallpaper lookup";

    fn delivery_stream(
        OnBus {
            buses,
            inputs: unsplash_key,
        }: Self::StreamInputs,
    ) -> impl Stream<Item = SnapshotDelivery<Self>> + Send {
        stream::once(wallpaper_place_article::daemon_availability()).while_available(
            move || {
                let unsplash_key = unsplash_key.clone();
                internet_connectivity_gate::while_online(buses.clone(), move || {
                    let unsplash_key = unsplash_key.clone();
                    wallpaper_place_article::displayed()
                        .distinct_until_changed()
                        .flat_map(move |displayed| {
                            displayed_lookups(displayed, unsplash_key.clone())
                        })
                })
            },
            || SnapshotDelivery::SourceUnavailable,
        )
    }
}

fn displayed_lookups(
    displayed: Result<DisplayedWallpaper, shell_command_output::Error>,
    unsplash_key: PathBuf,
) -> impl Stream<Item = SnapshotDelivery<Lookup>> + Send {
    let credited_photo = match displayed {
        Err(failure) => Err(SnapshotDelivery::live_push(Err(Failure::Query(failure)))),
        Ok(DisplayedWallpaper::NoImageFile) => Err(SnapshotDelivery::SourceUnavailable),
        Ok(DisplayedWallpaper::ImageFile(path)) => wallpaper_place_article::photo_id(&path)
            .map(|id| (path, id))
            .ok_or(SnapshotDelivery::SourceUnavailable),
    };
    match credited_photo {
        Err(settled) => stream::iter([settled]).left_stream(),
        Ok((path, id)) => {
            let unresolved = Lookup::from(&unsplash_photo_article::unresolved(&path, &id));
            let resolved = async move {
                SnapshotDelivery::live_push(
                    unsplash_photo_article::resolve(path, id, &unsplash_key)
                        .await
                        .map(|wallpaper| Lookup::from(&wallpaper))
                        .map_err(Failure::Resolve),
                )
            };
            stream::iter([SnapshotDelivery::live_push(Ok(unresolved))])
                .chain(stream::once(resolved))
                .right_stream()
        }
    }
}

impl Lookup {
    pub(super) fn indicator(&self) -> GroupIndicator<'_> {
        GroupIndicator::glyph_only(
            "Wallpaper lookup",
            Phosphor::Image(Weight::Regular).into(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Photo",
            dictionary_table([LabeledValue::new("File", self.photo.file_name.clone())]),
        )]
    }
}

impl WallpaperGroup {
    pub(super) fn lookup_listing(&self) -> IndicatorListing<'_> {
        self.lookup.indicator_listing(
            |held_snapshot| vec![held_snapshot.indicator()],
            WALLPAPER_GLYPH.into(),
        )
    }
}
