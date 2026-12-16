use std::time::{Duration, Instant};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
    value_controls::{
        PlaybackProgress, PlaybackTimeline, SeekAcceptance, SeekBar as PlaybackSeekBar, SeekMessage,
    },
};
use iced::{Element, Task, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
    NodeValue, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_commands::media_playback_audio::mpris_player_commands;
use sottomano_system_readings::{
    media_playback_audio::mpris_players::{Command, CommandOffer, Media, SeekMode, micros},
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};
use sottomano_toml_config::Config;

use super::player_group::{PlayerMessage, PlayerRowFromParent};

pub const SEEK_POSITION_NAME: &str = "Position";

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
            Task::done(PlayerMessage::SeekPosition(SeekPositionMessage::Seek(
                SeekMessage::Rejected,
            )))
        }
    })
}

pub struct SeekPosition {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum SeekPositionMessage {
    Seek(SeekMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SeekPositionMessage {
    fn from(message: NodeStateMessage) -> Self {
        SeekPositionMessage::State(message)
    }
}

impl PanelNode for SeekPosition {
    type Message = SeekPositionMessage;
    type FromParent<'parent> = PlayerRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SeekPositionMessage> {
        fn value_view<'node>(
            config: &'node Config,
            clock: Clock,
            row_input: PlayerRowFromParent<'node>,
        ) -> Element<'node, SeekPositionMessage> {
            NodeValue::from(row_input.media).view(config, |media| {
                match row_input.seek_bar.view(config, media, clock.instant) {
                    Some(bar) => bar.map(SeekPositionMessage::Seek),
                    None => Space::new().into(),
                }
            })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, SeekPositionMessage> {
            IconGlyph::from(Phosphor::HourglassMedium(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, clock, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, clock, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, clock, from_parent),
        }
    }

    fn update(
        &mut self,
        message: SeekPositionMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SeekPositionMessage> {
        match message {
            SeekPositionMessage::Seek(_) => NodeAction::None,
            SeekPositionMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for SeekPosition {
    fn name(&self) -> NodeName {
        NodeName::fixed(SEEK_POSITION_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card(Vec::new())
    }
}
