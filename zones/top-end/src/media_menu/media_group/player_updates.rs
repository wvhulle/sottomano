use std::time::Instant;

use corredo::{press_actions::ConfirmPress, value_controls::SeekMessage};
use iced::Task;
use sottomano_panel_nodes::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        node_tree::{ChildEvent, KeyedChildEvent, NodeAction},
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::latest_source_value::CommandOutcome,
};
use sottomano_system_readings::{
    desktop_windows_apps::window_edge_placement::WindowOwner,
    media_playback_audio::mpris_players::{Command, CoverArtUrl},
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
};

use super::{
    lyrics::TrackLyricsLookup,
    player_commands::{raise_by_mpris, send},
    player_group::{PlayerGroup, PlayerIndicatorMessage, PlayerMessage},
    player_readings::{CoverArt, SessionCoverArt},
    seek_position::seek_by,
    track::cover_art_load,
};

impl PlayerGroup {
    fn follow_media(&mut self, now: Instant) -> Task<PlayerMessage> {
        let Some(media) = self.readings.media.get() else {
            return Task::none();
        };
        self.readings.seek_bar.player_reported(media, now);
        if let SessionCoverArt::Loaded(art) = &self.readings.cover_art
            && !matches!(&media.art_url, CoverArtUrl::Advertised(shown) if *shown == art.url)
        {
            self.readings.cover_art = SessionCoverArt::NotLoaded;
        }
        let wanted_query = media.lyrics_query();
        let query_held = match &self.readings.lyrics {
            TrackLyricsLookup::Queried { query, .. } => wanted_query.as_ref() == Some(query),
            TrackLyricsLookup::Unqueried => wanted_query.is_none(),
        };
        if !query_held {
            self.readings.lyrics = match wanted_query {
                Some(query) => TrackLyricsLookup::Queried {
                    query,
                    lyrics: Box::default(),
                },
                None => TrackLyricsLookup::Unqueried,
            };
        }
        match cover_art_load(media, &self.readings.cover_art) {
            Some(art_load) => art_load,
            None => Task::none(),
        }
    }

    fn raised_window(&self) -> NodeAction<PlayerMessage> {
        let Some(media) = self.readings.media.get() else {
            return NodeAction::None;
        };
        match media.owner {
            OwnerProcess::Identified(pid) => {
                NodeAction::Shell(ShellRequest::FocusAppWindow(AppWindowFocus {
                    owner: WindowOwner::Process(pid),
                    unmatched: PlayerMessage::RaiseByMpris,
                }))
            }
            OwnerProcess::Unidentified => raise_by_mpris(&self.session_bus, media).into(),
        }
    }

    fn seek(&mut self, seek: SeekMessage, now: Instant) -> NodeAction<PlayerMessage> {
        let Some(media) = self.readings.media.get() else {
            return NodeAction::None;
        };
        seek_by(
            &self.session_bus,
            &mut self.readings.seek_bar,
            media,
            seek,
            now,
        )
        .into()
    }

    fn pressed(
        &mut self,
        message: PlayerIndicatorMessage,
        clock: Clock,
    ) -> NodeAction<PlayerMessage> {
        match message {
            PlayerIndicatorMessage::Raise => self.raised_window(),
            PlayerIndicatorMessage::Seek(seek) => self.seek(seek, clock.instant),
            PlayerIndicatorMessage::Command(command) => {
                send(&self.session_bus, &self.bus, command).into()
            }
            PlayerIndicatorMessage::Quit => match self.readings.quit_button.press() {
                ConfirmPress::Armed => NodeAction::None,
                ConfirmPress::Fire => send(&self.session_bus, &self.bus, Command::Quit).into(),
            },
            PlayerIndicatorMessage::CancelQuit => {
                self.readings.quit_button.disarm();
                NodeAction::None
            }
        }
    }

    pub fn update(&mut self, message: PlayerMessage, clock: Clock) -> NodeAction<PlayerMessage> {
        match message {
            PlayerMessage::Sampled(delivery) => {
                self.readings.media.receive(*delivery, clock);
                self.follow_media(clock.instant).into()
            }
            PlayerMessage::Lyrics(delivered_query, delivery) => {
                if let TrackLyricsLookup::Queried { query, lyrics } = &mut self.readings.lyrics
                    && *query == delivered_query
                {
                    lyrics.receive(*delivery, clock);
                }
                NodeAction::None
            }
            PlayerMessage::CommandRefused(refusal) => {
                self.readings
                    .media
                    .apply_command(CommandOutcome::Refused { refusal });
                NodeAction::None
            }
            PlayerMessage::ArtLoaded { url, handle } => {
                let still_shown = self.readings.media.get().is_some_and(|media| {
                    matches!(&media.art_url, CoverArtUrl::Advertised(shown) if *shown == url)
                });
                if still_shown {
                    self.readings.cover_art = SessionCoverArt::Loaded(CoverArt { url, handle });
                }
                NodeAction::None
            }
            PlayerMessage::RaiseByMpris => match self.readings.media.get() {
                Some(media) => raise_by_mpris(&self.session_bus, media).into(),
                None => NodeAction::None,
            },
            PlayerMessage::Seek(seek) => self.seek(seek, clock.instant),
            PlayerMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => self.pressed(message, clock),
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            PlayerMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
