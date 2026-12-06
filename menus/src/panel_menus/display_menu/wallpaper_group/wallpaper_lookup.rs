use std::{
    fmt::{Display, Formatter, Result as FmtResult},
    path::PathBuf,
};

use futures_rx::RxExt;
use iced::{
    Element, Subscription,
    futures::{Stream, StreamExt, stream},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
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

use super::{
    WALLPAPER_GLYPH, WallpaperGroup, WallpaperGroupNode, article_row::WallpaperArticle,
    photo_credit_row::Photo, place_row::WallpaperPlace,
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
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
        GroupIndicator::glyph_only("Wallpaper lookup", Phosphor::Image(Weight::Regular).into())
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
    pub(super) fn lookup_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.lookup.indicator_rows(
            |held_snapshot| vec![held_snapshot.indicator()],
            WALLPAPER_GLYPH.into(),
        )
    }
}

pub struct WallpaperLookupRow<'model> {
    pub group: WallpaperGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for WallpaperLookupRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
