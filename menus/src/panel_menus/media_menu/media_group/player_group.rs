use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{
        IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupInstance,
    },
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::mpris_players::Media,
};
use sottomano_toml_config::Config;

use super::{
    PlayerSession,
    seek_indicator::{SeekAvailability, SeekBar, seek_position_indicator},
    session_button_indicator::session_button_indicators,
    track_indicator::{
        player_headline_indicator, player_hover_card, track_hover_card::track_hover_card,
        track_indicator,
    },
    transport_indicator::transport_button_indicators,
};
use crate::group_indicators::{
    group_indicator::GroupIndicator, subscribed_snapshot::SubscribedSnapshot,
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

pub(super) fn player_headline<'view>(
    clock: Clock,
    player_snapshot: &'view SubscribedSnapshot<Media>,
    media: &'view Media,
) -> GroupIndicator<'view> {
    let gauge_fraction = media.progress.fraction(media.status, clock.instant);
    player_snapshot
        .indicator(
            |held_media| player_headline_indicator(held_media, gauge_fraction),
            Phosphor::MusicNotes(Weight::Regular).into(),
        )
        .with_hover_card(Box::new(move |_| player_hover_card(player_snapshot, media)))
}

pub(super) fn player_rows<'view>(
    config: &'view Config,
    clock: Clock,
    player_snapshot: &'view SubscribedSnapshot<Media>,
    media: &'view Media,
    session: &'view PlayerSession,
    lyrics_rows: Vec<GroupIndicator<'view>>,
    desktop_entries: &'view DesktopEntries,
) -> Vec<GroupIndicator<'view>> {
    let seek_rows = match SeekBar::seek_availability(media, clock.instant) {
        SeekAvailability::Seekable => vec![seek_position_indicator(config, clock, media, session)],
        SeekAvailability::Fixed => Vec::new(),
    };
    [
        track_indicator(config, media, &session.cover_art).with_hover_card(Box::new(
            move |card_clock| track_hover_card(player_snapshot, media, desktop_entries, card_clock),
        )),
    ]
    .into_iter()
    .chain(lyrics_rows)
    .chain(seek_rows)
    .chain(transport_button_indicators(media))
    .chain(session_button_indicators(config, media, session))
    .collect()
}
