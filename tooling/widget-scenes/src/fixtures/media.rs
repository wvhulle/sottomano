use std::time::Duration;

use reqwest::Url;
use sottomano_menus::{
    group_menus::group_menu_state::GroupMenuTopic,
    panel_menus::menu_routing::PanelMenusMessage,
    top_end_zone::{
        TopEndMessage,
        media_menu::{
            media_group::{MediaPlayersMessage, PlayerMessage},
            menu_routing::MediaMenuMessage,
        },
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    media_playback_audio::{
        lrclib_synced_lyrics::TrackLyrics,
        mpris_players::{
            Capabilities, CommandOffer, CoverArtUrl, LoopMode, Media, PlayerBusOwner,
            PlayerBusOwners, PlayerSetting, Progress, QueueOrder, SeekMode, Status, TrackAlbum,
            TrackSource, TrackTitle,
        },
    },
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

pub const SPOTIFY_BUS: &str = "org.mpris.MediaPlayer2.spotify";

fn media_message(message: MediaPlayersMessage) -> PanelMenusMessage {
    PanelMenusMessage::TopEnd(TopEndMessage::Media(MediaMenuMessage::MediaPlayers(
        message,
    )))
}

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    let showcased_players = [now_playing(clock), paused_video(clock)];
    let player_owners = showcased_players
        .iter()
        .enumerate()
        .map(|(position, media)| PlayerBusOwner {
            bus: media.bus.clone(),
            owner: format!(":1.{position}"),
        })
        .collect();
    let discovered =
        MediaPlayersMessage::Discovered(SnapshotDelivery::live_push(Ok(PlayerBusOwners {
            listed_players: player_owners,
        })));
    let samples = showcased_players.into_iter().map(|media| {
        MediaPlayersMessage::Instance(
            media.bus.clone(),
            PlayerMessage::Sampled(SnapshotDelivery::live_push(Ok(media))),
        )
    });
    let lyrics = now_playing(clock).lyrics_query().map(|query| {
        MediaPlayersMessage::Instance(
            SPOTIFY_BUS.to_owned(),
            PlayerMessage::Lyrics(query, SnapshotDelivery::single_read(Ok(low_tide_lyrics()))),
        )
    });
    MenuSeed {
        topic: GroupMenuTopic::Media,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::Media],
        messages: std::iter::once(discovered)
            .chain(samples)
            .chain(lyrics)
            .map(media_message)
            .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

fn low_tide_lyrics() -> TrackLyrics {
    TrackLyrics::synced_from_lrc(
        "[01:02.00]Salt on the window, sand in the sheets\n[01:08.00]Gulls over the harbour \
         wall\n[01:14.00]You said the sea would keep\n[01:20.00]<01:20.00>Low <01:20.90>tide, \
         <01:22.40>low <01:23.30>tide\n[01:26.00]Everything we lost comes back in\n[01:32.00]Low \
         tide, low tide\n[01:38.00]",
    )
}

fn now_playing(clock: Clock) -> Media {
    Media {
        bus: SPOTIFY_BUS.to_owned(),
        owner: OwnerProcess::Unidentified,
        identity: "Spotify".to_owned(),
        title: TrackTitle::Titled("Low Tide".to_owned()),
        artists: vec!["The Harbour Lights".to_owned()],
        album: TrackAlbum::OnAlbum("Saltwater Songs".to_owned()),
        url: TrackSource::Located(
            Url::parse("https://music.youtube.com/watch?v=low-tide-saltwater-songs")
                .expect("the fixture track url is well formed"),
        ),
        status: Status::Playing,
        progress: Progress::Timed {
            position: Duration::from_secs(83),
            sampled_at: clock.instant,
            length: Duration::from_secs(241),
            rate: 1.0,
        },
        art_url: CoverArtUrl::NotAdvertised,
        capabilities: Capabilities {
            play: CommandOffer::Offered,
            pause: CommandOffer::Offered,
            stop: CommandOffer::Offered,
            seek: CommandOffer::Offered,
            go_next: CommandOffer::Offered,
            go_previous: CommandOffer::Offered,
            raise: CommandOffer::Offered,
            quit: CommandOffer::Offered,
        },
        queue_order: PlayerSetting::Controllable(QueueOrder::InOrder),
        loop_mode: PlayerSetting::Controllable(LoopMode::Off),
        seek_mode: SeekMode::Relative,
    }
}

fn paused_video(clock: Clock) -> Media {
    Media {
        bus: "org.mpris.MediaPlayer2.firefox.instance_1_42".to_owned(),
        identity: "Mozilla Firefox".to_owned(),
        title: TrackTitle::Titled("Lofi beats to study to".to_owned()),
        artists: vec!["Lofi Girl".to_owned()],
        album: TrackAlbum::NoAlbum,
        status: Status::Paused,
        progress: Progress::Timed {
            position: Duration::from_secs(1312),
            sampled_at: clock.instant,
            length: Duration::from_secs(3600),
            rate: 1.0,
        },
        queue_order: PlayerSetting::Uncontrollable,
        loop_mode: PlayerSetting::Uncontrollable,
        ..now_playing(clock)
    }
}
