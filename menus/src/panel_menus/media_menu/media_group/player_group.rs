use std::{iter::once, rc::Rc};

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{
        IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupInstance, NodeName,
    },
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::mpris_players::{CommandOffer, Media, Status},
};
use sottomano_toml_config::Config;

use super::{
    MediaGroup, MediaInteraction, MediaMessage, PlayerInteraction,
    lyrics::TrackLyricLine,
    player_interaction,
    seek_position::{SeekAvailability, SeekBar, SeekPosition},
    session_buttons::{QuitButton, StopButton},
    track::{PlayerHeadline, PlayingTrack},
    transport::transport_buttons,
};
use crate::{
    group_indicators::{
        panel_node::{ErasedIndicator, ErasedNode, GroupScroll, IndicatorGroup, PanelNode},
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::media_menu::media_group::{PlayerSession, SeekMessage},
};

pub(super) fn player_group_identity(media: &Media, bus: &str) -> IndicatorGroupIdentity {
    IndicatorGroupIdentity {
        family: IndicatorGroupFamily::Media,
        instance: IndicatorGroupInstance::Session {
            durable: media.identity.clone().into(),
            session: bus.to_owned().into(),
        },
    }
}

#[derive(Clone, Copy)]
pub struct PlayerGroup<'model> {
    pub media_group: &'model MediaGroup,
    pub player_snapshot: &'model SubscribedSnapshot<Media>,
    pub media: &'model Media,
    pub session: &'model PlayerSession,
    pub desktop_entries: &'model DesktopEntries,
    pub clock: Clock,
}

impl<'model> PanelNode<'model> for PlayerGroup<'model> {
    type Message = MediaMessage;
    type Interaction = MediaInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        self.media_group.player_group_title(self.media)
    }

    fn source(&self, _config: &Config) -> Subscription<MediaMessage> {
        self.media_group.progress_tick()
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let player = *self;
        let media = self.media;
        let seek = match SeekBar::seek_availability(media, self.clock.instant) {
            SeekAvailability::Seekable => Some(ErasedIndicator(SeekPosition { player }).into()),
            SeekAvailability::Fixed => None,
        };
        let stop = (media.capabilities.stop == CommandOffer::Offered
            && media.status != Status::Stopped)
            .then(|| ErasedIndicator(StopButton { media }).into());
        let quit = (media.capabilities.quit == CommandOffer::Offered)
            .then(|| ErasedIndicator(QuitButton { player }).into());
        once(ErasedIndicator(PlayingTrack { player }).into())
            .chain(
                self.media_group
                    .track_lyrics(media)
                    .map(|lyrics| ErasedIndicator(TrackLyricLine { player, lyrics }).into()),
            )
            .chain(seek)
            .chain(transport_buttons(media).map(|control| ErasedIndicator(control).into()))
            .chain(stop)
            .chain(quit)
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for PlayerGroup<'model> {
    type Headline = ErasedIndicator<PlayerHeadline<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        player_group_identity(self.media, self.media.bus.as_str())
    }

    fn headline(&self) -> ErasedIndicator<PlayerHeadline<'model>> {
        ErasedIndicator(PlayerHeadline { player: *self })
    }

    fn scroll(&self) -> GroupScroll<'model, MediaInteraction> {
        let bus = self.media.bus.as_str();
        match SeekBar::seek_availability(self.media, self.clock.instant) {
            SeekAvailability::Seekable => GroupScroll::Forwarded {
                does: "seek in the track",
                on_scroll: Rc::new(move |delta| {
                    player_interaction(bus, PlayerInteraction::Seek(SeekMessage::Scroll(delta)))
                }),
            },
            SeekAvailability::Fixed => GroupScroll::NotForwarded,
        }
    }
}
