use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::MouseGesture, indicator_group_identity::NodeName,
};

use crate::{
    group_indicators::{
        indicator_controls::IndicatorPinning,
        indicator_drawing::{IndicatorFace, IndicatorReadout},
        panel_node::{Held, Indicator, PanelNode, Press, ValuePlace, ValueView},
    },
    panel_menus::media_menu::media_group::{
        MediaInteraction, PlayerGroup, TrackTitle, track::track_hover_card::track_hover_card,
    },
};
pub(super) mod track_hover_card;
use iced::{
    Task,
    widget::{rich_text, span, text::Span},
};
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    icon_catalog::icon_handle::IconHandle,
    shell_theme::{
        status_look::{Activity, StatusLook},
        themed_text::resolved_font_faces,
    },
};
use sottomano_system_readings::{
    media_playback_audio::{
        mpris_players,
        mpris_players::{Command, CommandOffer, CoverArtUrl, Media, Status},
    },
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    MediaMessage, PlayerInteraction, PlayerSession, RAISE_PLAYER_HINT, SessionCoverArt,
    player_interaction,
};
use crate::group_indicators::{
    indicator_drawing::{NodeIcon, ReadoutGauge},
    subscribed_snapshot::SubscribedSnapshot,
};

fn playback_state(media: &Media) -> StatusLook {
    if media.status == Status::Playing {
        StatusLook {
            severity: Severity::Good,
            ..StatusLook::default()
        }
    } else {
        StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        }
    }
}

pub(super) fn label_spans<'view>(config: &Config, media: &Media) -> Vec<Span<'view>> {
    let title = match &media.title {
        TrackTitle::Titled(title) => title,
        TrackTitle::Untitled => &media.identity,
    };
    vec![span(title.clone()).font(resolved_font_faces(&config.theme.font).regular)]
}

pub(super) fn player_hover_card(
    player_snapshot: &SubscribedSnapshot<Media>,
    media: &Media,
) -> Vec<Section> {
    player_snapshot.hover_card_with(vec![Section::new(
        "Status",
        dictionary_table([
            LabeledValue::new("Player", media.identity.clone()),
            LabeledValue::new("State", media.status.label()),
        ]),
    )])
}

pub(super) fn cover_art_load(media: &Media, session: &PlayerSession) -> Option<Task<MediaMessage>> {
    let CoverArtUrl::Advertised(url) = media.art_url.clone() else {
        return None;
    };
    if let SessionCoverArt::Loaded(_) = session.cover_art {
        return None;
    }
    let bus = media.bus.clone();
    let loading = {
        let url = url.clone();
        async move { mpris_players::load_art(&url).await }
    };
    Some(Task::future(loading).and_then(move |pixels| {
        Task::done(MediaMessage::ArtLoaded {
            bus: bus.clone(),
            url: url.clone(),
            handle: IconHandle::from(&pixels),
        })
    }))
}

pub struct PlayingTrack<'model> {
    pub player: PlayerGroup<'model>,
}

impl<'model> PanelNode<'model> for PlayingTrack<'model> {
    type Message = MediaMessage;
    type Interaction = MediaInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Track")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        match &self.player.session.cover_art {
            SessionCoverArt::Loaded(art) => NodeIcon::Image(art.handle.clone()),
            SessionCoverArt::NotLoaded => {
                NodeIcon::Glyph(Phosphor::VinylRecord(Weight::Regular).into())
            }
        }
    }

    fn status(&self) -> StatusLook {
        playback_state(self.player.media)
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        track_hover_card(
            self.player.player_snapshot,
            self.player.media,
            self.player.desktop_entries,
            clock,
        )
    }
}

impl<'model> Indicator<'model> for PlayingTrack<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, MediaInteraction> {
        let media = self.player.media;
        let raisable = media.owner != OwnerProcess::Unidentified
            || media.capabilities.raise == CommandOffer::Offered;
        match gesture {
            MouseGesture::LeftClick if raisable => Press::Does {
                does: RAISE_PLAYER_HINT,
                interaction: player_interaction(
                    &media.bus,
                    PlayerInteraction::Command(Command::Raise),
                ),
            },
            MouseGesture::LeftClick
            | MouseGesture::MiddleClick
            | MouseGesture::RightClick
            | MouseGesture::Scroll => Press::Inert,
        }
    }

    fn pinning(&self, _config: &Config) -> IndicatorPinning {
        IndicatorPinning::Unpinnable
    }

    fn value_view(
        &self,
        _reading: &'model (),
        _face: &IndicatorFace,
        config: &'model Config,
        _place: ValuePlace,
        _clock: Clock,
    ) -> ValueView<'model, MediaInteraction> {
        ValueView::Shown(
            rich_text(label_spans(config, self.player.media))
                .style(StatusLook::default().text_style())
                .size(config.theme.font.text_size_px)
                .into(),
        )
    }
}

pub struct PlayerHeadline<'model> {
    pub player: PlayerGroup<'model>,
}

impl<'model> PanelNode<'model> for PlayerHeadline<'model> {
    type Message = MediaMessage;
    type Interaction = MediaInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Player")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match SimpleIcon::titled(&self.player.media.identity) {
            Some(brand_icon) => IconGlyph::from(brand_icon),
            None => Phosphor::MusicNotes(Weight::Regular).into(),
        })
    }

    fn status(&self) -> StatusLook {
        playback_state(self.player.media)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        player_hover_card(self.player.player_snapshot, self.player.media)
    }
}

impl<'model> Indicator<'model> for PlayerHeadline<'model> {
    type Reading = Media;

    fn reading(&self) -> Held<'model, Media> {
        Held::from(self.player.player_snapshot)
    }

    fn readout(
        &self,
        media: &'model Media,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            gauge: match media.progress.fraction(media.status, clock.instant) {
                Some(fraction) => ReadoutGauge::Gauged {
                    fill: fraction,
                    live: fraction,
                },
                None => ReadoutGauge::Ungauged,
            },
            ..IndicatorReadout::default()
        }
    }
}
