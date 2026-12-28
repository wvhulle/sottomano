use std::time::Instant;

use corredo::{press_actions::ConfirmPress, value_controls::SeekMessage};
use iced::Task;
use sottomano_panel_nodes::{
    group_indicators::{app_window_focus::AppWindowFocus, node_tree::NodeAction},
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::{
    desktop_windows_apps::window_edge_placement::WindowOwner,
    media_playback_audio::mpris_players::{Command, CoverArtUrl, MediaSource},
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
};

use super::{
    lyrics::TrackLyricsLookup,
    player_commands::{raise_by_mpris, send},
    player_group::{PlayerGroup, PlayerIndicatorMessage, PlayerMessage},
    player_readings::SessionCoverArt,
    seek_position::seek_by,
    track::cover_art_load,
};

impl PlayerGroup {
    pub(super) fn follow_media(
        &mut self,
        media: &LatestSourceValue<MediaSource>,
        now: Instant,
    ) -> Task<PlayerMessage> {
        let Some(media) = media.get() else {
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

    fn raised_window(&self, media: &LatestSourceValue<MediaSource>) -> NodeAction<PlayerMessage> {
        let Some(media) = media.get() else {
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

    pub(super) fn seek(
        &mut self,
        media: &LatestSourceValue<MediaSource>,
        seek: SeekMessage,
        now: Instant,
    ) -> NodeAction<PlayerMessage> {
        let Some(media) = media.get() else {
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

    pub(super) fn pressed(
        &mut self,
        media: &LatestSourceValue<MediaSource>,
        message: PlayerIndicatorMessage,
        clock: Clock,
    ) -> NodeAction<PlayerMessage> {
        match message {
            PlayerIndicatorMessage::Raise => self.raised_window(media),
            PlayerIndicatorMessage::Seek(seek) => self.seek(media, seek, clock.instant),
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
}
