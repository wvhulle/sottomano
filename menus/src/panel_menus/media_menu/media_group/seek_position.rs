use std::time::{Duration, Instant};

use corredo::value_controls::{
    PlaybackProgress, PlaybackTimeline, SeekAcceptance, SeekBar as PlaybackSeekBar, SeekMessage,
};
use iced::{Element, Task, widget::Row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{PressAction, hover_card_body::Section},
    indicator_group_identity::NodeName,
};
use sottomano_system_commands::media_playback_audio::mpris_player_commands;
use sottomano_system_readings::media_playback_audio::mpris_players::{
    Command, CommandOffer, Media, SeekMode, micros,
};
use sottomano_toml_config::Config;

use super::{
    MediaInteraction, MediaMessage, PlayerInteraction, PlayerSession, player_fallback_message,
    player_group::PlayerGroup, player_interaction,
};
use crate::group_indicators::{
    indicator_controls::IndicatorPinning,
    indicator_drawing::{IndicatorFace, NodeIcon},
    panel_node::{Held, Indicator, PanelNode, ValuePlace, ValueView},
};

#[derive(Debug, Default)]
pub struct SeekBar {
    playback: PlaybackSeekBar<SeekMode>,
}

fn playback_progress(media: &Media, now: Instant) -> PlaybackProgress {
    let Some(played) = media.progress.played(media.status, now) else {
        return PlaybackProgress::Untimed;
    };
    let Some(length) = media.progress.length() else {
        return PlaybackProgress::Untimed;
    };
    PlaybackProgress::Timed { played, length }
}

fn playback_timeline(media: &Media, now: Instant) -> PlaybackTimeline<SeekMode> {
    let progress = playback_progress(media, now);
    let seek_acceptance = match (progress, &media.seek_mode) {
        (PlaybackProgress::Timed { .. }, _) | (_, SeekMode::Absolute(_)) => {
            SeekAcceptance::Accepted
        }
        (PlaybackProgress::Untimed, SeekMode::Relative) => SeekAcceptance::Refused,
    };
    PlaybackTimeline {
        progress,
        session: media.seek_mode.clone(),
        seek_acceptance,
    }
}

impl SeekBar {
    pub fn update(&mut self, message: SeekMessage, media: &Media, now: Instant) -> Option<Command> {
        let target = self
            .playback
            .update(message, &playback_timeline(media, now))?;
        seek_to(media, target, now)
    }

    pub fn player_reported(&mut self, media: &Media, now: Instant) {
        self.playback
            .player_reported(&playback_timeline(media, now));
    }

    pub fn seek_availability(media: &Media, now: Instant) -> SeekAvailability {
        if media.capabilities.seek == CommandOffer::Offered
            && media.progress.length().is_some()
            && media.progress.played(media.status, now).is_some()
        {
            SeekAvailability::Seekable
        } else {
            SeekAvailability::Fixed
        }
    }

    pub fn view<'view>(
        &self,
        config: &Config,
        media: &Media,
        now: Instant,
    ) -> Option<Element<'view, SeekMessage>> {
        if media.capabilities.seek == CommandOffer::NotOffered {
            return None;
        }
        self.playback.view(
            config.theme.font.icon_size_px,
            config.theme.line_widths.sliders_progress_and_markers,
            &playback_timeline(media, now),
        )
    }
}

fn seek_to(media: &Media, target: Duration, now: Instant) -> Option<Command> {
    match &media.seek_mode {
        SeekMode::Absolute(track) => Some(Command::SetPosition(track.clone(), target)),
        SeekMode::Relative => {
            let played = media.progress.played(media.status, now)?;
            Some(Command::Seek(micros(target) - micros(played)))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeekAvailability {
    Seekable,
    Fixed,
}

pub(super) fn seek_by(
    session: &mut PlayerSession,
    media: &Media,
    message: SeekMessage,
    now: Instant,
) -> Task<MediaMessage> {
    let Some(command) = session.seek_bar.update(message, media, now) else {
        return Task::none();
    };
    let bus = media.bus.clone();
    Task::future(mpris_player_commands::control(bus.clone(), command)).then(move |dispatched| {
        match dispatched {
            Ok(()) => Task::none(),
            Err(bus_failure) => {
                tracing::warn!("mpris {bus}: seeking: {bus_failure}");
                Task::done(player_fallback_message(
                    &bus,
                    PlayerInteraction::Seek(SeekMessage::Rejected),
                ))
            }
        }
    })
}

pub struct SeekPosition<'model> {
    pub player: PlayerGroup<'model>,
}

impl<'model> PanelNode<'model> for SeekPosition<'model> {
    type Message = MediaMessage;
    type Interaction = MediaInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Position")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::HourglassMedium(Weight::Regular).into())
    }
}

impl<'model> Indicator<'model> for SeekPosition<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn press_actions(&self) -> Vec<PressAction> {
        PlaybackSeekBar::<SeekMode>::press_actions()
            .into_iter()
            .collect()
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
        clock: Clock,
    ) -> ValueView<'model, MediaInteraction> {
        let media = self.player.media;
        let bus = media.bus.as_str();
        ValueView::Shown(
            self.player
                .session
                .seek_bar
                .view(config, media, clock.instant)
                .map_or_else(
                    || Row::new().into(),
                    |bar| {
                        bar.map(move |seek| player_interaction(bus, PlayerInteraction::Seek(seek)))
                    },
                ),
        )
    }
}
