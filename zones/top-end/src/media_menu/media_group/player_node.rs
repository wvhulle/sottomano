use corredo::theming::text_color;
use iced::{Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        CardOffer, ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
        KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures, NodeValue,
        Presence, group_state_changed, indicator_state_changed, panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    indicator_group_key::NodeName,
    indicator_keys::player_indicators::PlayerIndicatorKey,
    menu_handles::menu_group_keys::MediaGroupKey,
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::media_playback_audio::{
    lrclib_synced_lyrics::TrackLyricsSource,
    mpris_players::{CoverArtUrl, Media, Status, TrackTitle, mpris_player_name},
};
use sottomano_toml_config::{Config, panel_menus::media_menu::media_lyrics::LrclibLookup};

use super::{
    lyrics::TrackLyricsLookup,
    player_commands::raise_by_mpris,
    player_group::{PlayerGroup, PlayerMessage},
    player_readings::{CoverArt, PlayerInput, SessionCoverArt},
    track::{playback_state, player_section},
};
use crate::media_menu::{MediaInput, MediaMenu, menu_routing::MediaMenuMessage};

impl PlayerGroup {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::MusicNotes(Weight::Regular).into()
    }
}

impl GroupNode for PlayerGroup {
    type Parent = MediaMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn presence(&self, input: MediaInput<'_>) -> Presence {
        let media = &input.player_media[&self.bus];
        match NodeValue::from(media) {
            NodeValue::Fresh(media) | NodeValue::Stale(media) => match media.title {
                TrackTitle::Titled(_) => Presence::Listed,
                TrackTitle::Untitled => Presence::Unlisted,
            },
            NodeValue::Missing(_) if media.failure().is_some() => Presence::Listed,
            NodeValue::Missing(_) => Presence::Unlisted,
        }
    }

    fn child_input<'node>(&'node self, input: MediaInput<'node>) -> PlayerInput<'node> {
        PlayerInput {
            media: &input.player_media[&self.bus],
            readings: &self.readings,
            desktop_entries: input.desktop_entries,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        input: MediaInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let player_input = self.child_input(input);
        let titled_players = || {
            input.player_media.iter().filter(|(_bus, media)| {
                matches!(
                    media.get(),
                    Some(Media {
                        title: TrackTitle::Titled(_),
                        ..
                    })
                )
            })
        };
        let numbered_names = NodeName::numbered_namesakes(
            titled_players()
                .filter_map(|(_bus, media)| media.get())
                .map(|media| media.identity.clone()),
        );
        let title = titled_players()
            .zip(numbered_names)
            .find(|((bus, _media), _name)| **bus == self.bus)
            .map_or_else(
                || mpris_player_name(&self.bus).to_owned(),
                |(_player, name)| name.to_string(),
            );
        let size = config.theme.font.icon_size_px;
        let icon = match player_input.media.get() {
            Some(media) => {
                let glyph = match SimpleIcon::titled(&media.identity) {
                    Some(brand_icon) => brand_icon.into(),
                    None => self.node_glyph(),
                };
                status_glyph(glyph, playback_state(media), size)
            }
            None => self.node_glyph().view(size, text_color),
        };
        let progress = NodeValue::from(player_input.media).view(config, |media| {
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
        });
        GroupHeadline {
            title,
            icon,
            value: HeadlineValue::Shown(progress),
            gestures: match placement {
                DrawPlacement::Handle(_) => NodeGestures::default(),
                DrawPlacement::PanelItem
                | DrawPlacement::GroupRow(_)
                | DrawPlacement::IndicatorRow(_) => {
                    self.press_states.offered(self, player_input, config)
                }
            },
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: MediaInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> CardOffer {
        let player_input = self.child_input(input);
        CardOffer::Card(
            self.press_states
                .offered(self, player_input, config)
                .hover_card([player_section(player_input.media)]),
        )
    }

    fn update(
        &mut self,
        group_key: &MediaGroupKey,
        message: PlayerMessage,
        input: MediaInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<PlayerMessage> {
        let media = &input.player_media[&self.bus];
        match message {
            PlayerMessage::Lyrics(delivered_query, delivery) => {
                if let TrackLyricsLookup::Queried { query, lyrics } = &mut self.readings.lyrics
                    && *query == delivered_query
                {
                    lyrics.receive(*delivery, clock);
                }
                NodeAction::None
            }
            PlayerMessage::CommandRefused(_) => {
                unreachable!("the menu applies a refused command to its media reading")
            }
            PlayerMessage::ArtLoaded { url, handle } => {
                let still_shown = media.get().is_some_and(|media| {
                    matches!(&media.art_url, CoverArtUrl::Advertised(shown) if *shown == url)
                });
                if still_shown {
                    self.readings.cover_art = SessionCoverArt::Loaded(CoverArt { url, handle });
                }
                NodeAction::None
            }
            PlayerMessage::RaiseByMpris => match media.get() {
                Some(media) => raise_by_mpris(&self.session_bus, media).into(),
                None => NodeAction::None,
            },
            PlayerMessage::Seek(seek) => self.seek(media, seek, clock.instant),
            PlayerMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => self.pressed(media, message, clock),
                ChildEvent::State(message) => indicator_state_changed(
                    &mut self.indicators,
                    key,
                    message,
                    group_key,
                    &self.state,
                ),
            },
            PlayerMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn parent_reading_changed(
        &mut self,
        _group_key: &MediaGroupKey,
        input: MediaInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<PlayerMessage> {
        self.follow_media(&input.player_media[&self.bus], clock.instant)
            .into()
    }

    fn subscription(&self, input: MediaInput<'_>, config: &Config) -> Subscription<PlayerMessage> {
        let Some(media) = input.player_media[&self.bus].get() else {
            return Subscription::none();
        };
        let lyrics_live =
            self.liveness_among([PlayerIndicatorKey::Lyrics], &self.state) != Liveness::Closed;
        let lookup_enabled =
            config.panel_menus.media.player.lyrics.lrclib_lookup == LrclibLookup::Enabled;
        match &self.readings.lyrics {
            TrackLyricsLookup::Queried { query, lyrics }
                if lyrics.get().is_none()
                    && lyrics_live
                    && lookup_enabled
                    && media.status == Status::Playing =>
            {
                self.system_bus
                    .subscription(|bus| {
                        source_subscription(TrackLyricsSource {
                            system_bus: bus,
                            lyrics_query: query.clone(),
                        })
                        .with(query.clone())
                    })
                    .map(|(key, fetch)| PlayerMessage::Lyrics(key, Box::new(fetch)))
            }
            TrackLyricsLookup::Queried { .. } | TrackLyricsLookup::Unqueried => {
                Subscription::none()
            }
        }
    }
}

impl From<KeyedGroupMessage<MediaGroupKey, PlayerMessage>> for MediaMenuMessage {
    fn from(keyed: KeyedGroupMessage<MediaGroupKey, PlayerMessage>) -> Self {
        let MediaGroupKey::Player(player) = keyed.key else {
            unreachable!("only a player sends player messages")
        };
        MediaMenuMessage::Player(player, keyed.message)
    }
}

impl TryFrom<MediaMenuMessage> for PlayerMessage {
    type Error = MediaMenuMessage;

    fn try_from(message: MediaMenuMessage) -> Result<Self, MediaMenuMessage> {
        match message {
            MediaMenuMessage::Player(_bus, message) => Ok(message),
            other => Err(other),
        }
    }
}
