use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::{Duration, Instant},
};

use corredo::{
    popovers::ControlledValue,
    theming::text_color,
    value_controls::{
        PlaybackProgress, PlaybackTimeline, SeekAcceptance, SeekBar as PlaybackSeekBar, SeekMessage,
    },
};
use iced::{Element, Task, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_keys::player_indicators::PlayerIndicatorKey,
};
use sottomano_system_commands::media_playback_audio::mpris_player_commands;
use sottomano_system_readings::{
    media_playback_audio::mpris_players::{
        Command, CommandOffer, Media, MediaSource, Progress, SeekMode, micros,
    },
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};
use sottomano_toml_config::Config;

use super::player_group::{PlayerGroup, PlayerIndicatorMessage, PlayerInput, PlayerMessage};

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

pub(super) fn seek_offer(media: &LatestSourceValue<MediaSource>) -> CommandOffer {
    let Some(media) = media.get() else {
        return CommandOffer::NotOffered;
    };
    match media.progress {
        Progress::Timed { .. } => media.capabilities.seek,
        Progress::Untimed => CommandOffer::NotOffered,
    }
}

pub(super) fn seek_by(
    session_bus: &BusLink<SessionBus>,
    seek_bar: &mut SeekBar,
    media: &Media,
    message: SeekMessage,
    now: Instant,
) -> Task<PlayerMessage> {
    let Some(command) = seek_bar.update(message, media, now) else {
        return Task::none();
    };
    let BusLink::Connected(session_bus) = session_bus else {
        return Task::none();
    };
    let bus = media.bus.clone();
    Task::future(mpris_player_commands::control(
        session_bus.clone(),
        bus.clone(),
        command,
    ))
    .then(move |dispatched| match dispatched {
        Ok(()) => Task::none(),
        Err(bus_failure) => {
            tracing::warn!(bus = %bus, error = %bus_failure, "mpris seek refused");
            Task::done(PlayerMessage::Seek(SeekMessage::Rejected))
        }
    })
}

#[derive(Default)]
pub struct SeekPosition {
    pub state: ChildState,
    pub sections: BTreeMap<SeekPositionSection, SectionNode<SeekPosition>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeekPositionSection {}

impl Display for SeekPosition {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        PlayerIndicatorKey::Position.fmt(formatter)
    }
}

impl Index<SeekPositionSection> for SeekPosition {
    type Output = SectionNode<SeekPosition>;

    fn index(&self, section: SeekPositionSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SeekPosition {
    type ChildKey = SeekPositionSection;
    type Child = SectionNode<SeekPosition>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PlayerInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = SeekPositionSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PlayerGroup> for SeekPosition {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: PlayerInput<'_>, _clock: Clock) -> Presence {
        match seek_offer(&input.readings.media) {
            CommandOffer::Offered => Presence::Listed,
            CommandOffer::NotOffered => Presence::Unlisted,
        }
    }
    fn icon<'node>(
        &'node self,
        _input: PlayerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, PlayerIndicatorMessage> {
        IconGlyph::from(Phosphor::HourglassMedium(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }
    fn value<'node>(
        &'node self,
        input: PlayerInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, PlayerIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&input.readings.media).view(
            config,
            |media| match input.readings.seek_bar.view(config, media, clock.instant) {
                Some(bar) => bar.map(PlayerIndicatorMessage::Seek),
                None => Space::new().into(),
            },
        ))
    }
}
