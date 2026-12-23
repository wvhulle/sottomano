use std::{sync::Arc, time::Instant};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_controls::IndicatorPinning,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, NodeStateMessage,
        NodeValue, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    icon_catalog::icon_handle::IconHandle,
    indicator_group_identity::{
        IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupInstance, NodeName,
    },
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::{
    Source,
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::{
        lrclib_synced_lyrics::{LyricsQuery, TrackLyrics, TrackLyricsSource},
        mpris_players::{Media, MediaSource, TrackTitle, mpris_player_name},
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};
use sottomano_toml_config::Config;

use super::{
    lyrics::{TrackLyricLine, TrackLyricsLookup},
    seek_position::{
        SEEK_POSITION_NAME, SeekAvailability, SeekBar, SeekPosition, SeekPositionMessage,
    },
    session_buttons::{QUIT_NAME, QuitButton, QuitMessage, STOP_NAME, StopButton, StopMessage},
    track::{
        PlayingTrack, PlayingTrackMessage, TRACK_NAME, TrackFromParent, playback_state,
        player_section,
    },
    transport::{TransportControl, TransportKind, TransportMessage},
};

pub struct CoverArt {
    pub url: String,
    pub handle: IconHandle,
}

pub enum SessionCoverArt {
    NotLoaded,
    Loaded(CoverArt),
}

#[derive(Clone, Copy)]
pub struct PlayerRowFromParent<'parent> {
    pub media: &'parent LatestSourceValue<MediaSource>,
    pub lyrics: &'parent TrackLyricsLookup,
    pub cover_art: &'parent SessionCoverArt,
    pub seek_bar: &'parent SeekBar,
}

#[derive(Clone, Copy)]
pub struct PlayerHeaderFromParent<'parent> {
    pub seek: SeekAvailability,
    pub desktop_entries: &'parent DesktopEntries,
}

pub struct PlayerGroup {
    pub bus: String,
    pub name: NodeName,
    pub media: LatestSourceValue<MediaSource>,
    pub lyrics: TrackLyricsLookup,
    pub cover_art: SessionCoverArt,
    pub seek_bar: SeekBar,
    pub track: PlayingTrack,
    pub lyrics_line: TrackLyricLine,
    pub seek_position: SeekPosition,
    pub transport_controls: Vec<TransportControl>,
    pub stop: StopButton,
    pub quit: QuitButton,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum PlayerMessage {
    Sampled(Result<Arc<Media>, <MediaSource as Source>::SourceError>),
    Lyrics(
        LyricsQuery,
        Result<Arc<TrackLyrics>, <TrackLyricsSource as Source>::SourceError>,
    ),
    CommandRefused(<MediaSource as Source>::SourceError),
    ArtLoaded {
        url: String,
        handle: IconHandle,
    },
    RaiseByMpris,
    Track(PlayingTrackMessage),
    LyricsLine(NodeStateMessage),
    SeekPosition(SeekPositionMessage),
    Transport(TransportKind, TransportMessage),
    Stop(StopMessage),
    Quit(QuitMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PlayerMessage {
    fn from(message: NodeStateMessage) -> Self {
        PlayerMessage::State(message)
    }
}

pub(super) fn player_identity(bus: &str, durable: String) -> IndicatorGroupIdentity {
    IndicatorGroupIdentity {
        family: IndicatorGroupFamily::Media,
        instance: IndicatorGroupInstance::Session {
            durable: durable.into(),
            session: bus.to_owned().into(),
        },
    }
}

impl PlayerGroup {
    pub(super) fn row_input(&self) -> PlayerRowFromParent<'_> {
        PlayerRowFromParent {
            media: &self.media,
            lyrics: &self.lyrics,
            cover_art: &self.cover_art,
            seek_bar: &self.seek_bar,
        }
    }

    #[must_use]
    pub fn new(
        bus: String,
        identity: IndicatorGroupIdentity,
        session_bus: BusLink<SessionBus>,
        system_bus: BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(identity);
        let row_state =
            |name: &'static str| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        let unpinnable_state = |name: &'static str| IndicatorState {
            pinning: IndicatorPinning::Unpinnable,
            ..row_state(name)
        };
        Self {
            session_bus,
            system_bus,
            name: NodeName::Named(mpris_player_name(&bus).to_owned().into()),
            bus,
            media: LatestSourceValue::default(),
            lyrics: TrackLyricsLookup::Unqueried,
            cover_art: SessionCoverArt::NotLoaded,
            seek_bar: SeekBar::default(),
            track: PlayingTrack {
                state: unpinnable_state(TRACK_NAME),
            },
            lyrics_line: TrackLyricLine {
                state: row_state(TrackLyricsSource::NAME),
            },
            seek_position: SeekPosition {
                state: unpinnable_state(SEEK_POSITION_NAME),
            },
            transport_controls: [
                TransportKind::Shuffle,
                TransportKind::Previous,
                TransportKind::PlayOrPause,
                TransportKind::Next,
                TransportKind::Loop,
            ]
            .into_iter()
            .map(|kind| TransportControl {
                kind,
                state: row_state(kind.name()),
            })
            .collect(),
            stop: StopButton {
                state: row_state(STOP_NAME),
            },
            quit: QuitButton::new(row_state(QUIT_NAME)),
            state,
        }
    }

    pub fn presence(&self) -> Presence {
        match NodeValue::from(self.row_input().media) {
            NodeValue::Fresh(media) | NodeValue::Stale(media) => match media.title {
                TrackTitle::Titled(_) => Presence::Listed,
                TrackTitle::Untitled => Presence::Unlisted,
            },
            NodeValue::Missing(_) if self.media.failure().is_some() => Presence::Listed,
            NodeValue::Missing(_) | NodeValue::Valueless => Presence::Unlisted,
        }
    }

    pub fn header_input<'parent>(
        &self,
        clock: Clock,
        desktop_entries: &'parent DesktopEntries,
    ) -> PlayerHeaderFromParent<'parent> {
        PlayerHeaderFromParent {
            desktop_entries,
            seek: match self.media.get() {
                Some(media) => SeekBar::seek_availability(media, clock.instant),
                None => SeekAvailability::Fixed,
            },
        }
    }

    pub(super) fn track_input<'node>(
        &'node self,
        desktop_entries: &'node DesktopEntries,
    ) -> TrackFromParent<'node> {
        TrackFromParent {
            row_input: self.row_input(),
            desktop_entries,
        }
    }

    pub(super) fn icon_view<'node>(&self, config: &Config) -> Element<'node, PlayerMessage> {
        let size = config.theme.font.icon_size_px;
        let Some(media) = self.media.get() else {
            return IconGlyph::from(Phosphor::MusicNotes(Weight::Regular)).view(size, text_color);
        };
        let glyph = match SimpleIcon::titled(&media.identity) {
            Some(brand_icon) => IconGlyph::from(brand_icon),
            None => IconGlyph::from(Phosphor::MusicNotes(Weight::Regular)),
        };
        status_glyph(glyph, playback_state(media), size)
    }

    pub(super) fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, PlayerMessage> {
        NodeValue::from(self.row_input().media).view(config, |media| {
            match media.progress.fraction(media.status, clock.instant) {
                Some(fraction) => Gauge::new(
                    fraction,
                    playback_state(media),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into(),
                None => Space::new().into(),
            }
        })
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        desktop_entries: &'node DesktopEntries,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, PlayerMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        let track = self.track.state.menu_item(
            self.track
                .view(
                    config,
                    clock,
                    place,
                    self.track_input(desktop_entries),
                    &self.state,
                )
                .map(PlayerMessage::Track),
            &self.state,
        );
        let Some(media) = self.media.get() else {
            return vec![track];
        };
        let listed = |presence: Presence| presence == Presence::Listed;
        let lyrics = listed(self.presence_of_lyrics_line()).then(|| {
            self.lyrics_line.state.menu_item(
                self.lyrics_line
                    .view(config, clock, place, self.row_input(), &self.state)
                    .map(PlayerMessage::LyricsLine),
                &self.state,
            )
        });
        let seek = listed(self.presence_of_seek_position(media, clock.instant)).then(|| {
            self.seek_position.state.menu_item(
                self.seek_position
                    .view(config, clock, place, self.row_input(), &self.state)
                    .map(PlayerMessage::SeekPosition),
                &self.state,
            )
        });
        let transports = self
            .transport_controls
            .iter()
            .filter(|control| listed(control.presence(media)))
            .map(move |control| {
                let kind = control.kind;
                control.state.menu_item(
                    control
                        .view(config, clock, place, self.row_input(), &self.state)
                        .map(move |message| PlayerMessage::Transport(kind, message)),
                    &self.state,
                )
            });
        let stop = listed(StopButton::presence(media)).then(|| {
            self.stop.state.menu_item(
                self.stop
                    .view(config, clock, place, self.row_input(), &self.state)
                    .map(PlayerMessage::Stop),
                &self.state,
            )
        });
        let quit = listed(QuitButton::presence(media)).then(|| {
            self.quit.state.menu_item(
                self.quit
                    .view(config, clock, place, self.row_input(), &self.state)
                    .map(PlayerMessage::Quit),
                &self.state,
            )
        });
        [track]
            .into_iter()
            .chain(lyrics)
            .chain(seek)
            .chain(transports)
            .chain(stop)
            .chain(quit)
            .collect()
    }

    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        desktop_entries: &DesktopEntries,
    ) -> Option<HoverCard> {
        let row_input = self.row_input();
        let lent = self.row_input();
        let transport = self
            .transport_controls
            .iter()
            .find(|control| *row == control.name());
        match row {
            name if *name == self.track.name() => Some(self.track.hover_card(
                config,
                clock,
                self.track_input(desktop_entries),
                &self.state,
            )),
            name if *name == self.lyrics_line.name() => {
                Some(
                    self.lyrics_line
                        .hover_card(config, clock, lent, &self.state),
                )
            }
            name if *name == self.seek_position.name() => {
                Some(
                    self.seek_position
                        .hover_card(config, clock, lent, &self.state),
                )
            }
            name if *name == self.stop.name() => {
                Some(self.stop.hover_card(config, clock, lent, &self.state))
            }
            name if *name == self.quit.name() => {
                Some(self.quit.hover_card(config, clock, lent, &self.state))
            }
            _ => match transport {
                Some(control) => Some(control.hover_card(config, clock, lent, &self.state)),
                None => Some(
                    self.gestures(config, self.header_input(clock, desktop_entries))
                        .hover_card([player_section(row_input.media)]),
                ),
            },
        }
    }

    pub fn presence_of_seek_position(&self, media: &Media, now: Instant) -> Presence {
        match SeekBar::seek_availability(media, now) {
            SeekAvailability::Seekable => Presence::Listed,
            SeekAvailability::Fixed => Presence::Unlisted,
        }
    }

    pub fn presence_of_lyrics_line(&self) -> Presence {
        let row_input = self.row_input();
        let TrackLyricsLookup::Queried { lyrics, .. } = &row_input.lyrics else {
            return Presence::Unlisted;
        };
        if lyrics.awaits_first_value() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }
}
