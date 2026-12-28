use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
    rc::Rc,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    press_actions::{ConfirmButton, ConfirmPolicy, MouseGesture},
    theming::text_color,
    value_controls::SeekMessage,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_controls::IndicatorPinning,
    node_tree::{
        BusLink, CardOffer, ChildNodes, DrawPlacement, GestureResponse, GroupHeadline, GroupState,
        HeadlineValue, IndicatorNode, KeyedChildEvent, Liveness, NodeGestures, NodeStateMessage,
        NodeValue, Presence, PressStates,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{SourceDelivery, source_subscription},
        clock::Clock,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::latest_source_value::LatestSourceValue,
    icon_catalog::icon_handle::IconHandle,
    indicator_group_key::{
        IndicatorGroupFamily, IndicatorGroupInstance, IndicatorGroupKey, NodeName,
    },
    indicator_keys::player_indicators::PlayerIndicatorKey,
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::{
    Source,
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::{
        lrclib_synced_lyrics::{LyricsQuery, TrackLyricsSource},
        mpris_players::{
            Command, CommandOffer, MediaSource, Status, TrackTitle, mpris_player_name,
        },
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};
use sottomano_toml_config::{Config, panel_menus::media_menu::media_lyrics::LrclibLookup};

pub use super::player_readings::{PlayerInput, PlayerReadings, SessionCoverArt};
use super::{
    lyrics::{TrackLyricLine, TrackLyricsLookup},
    seek_position::{SeekBar, SeekPosition, seek_offer},
    session_buttons::{QuitButton, StopButton},
    track::{PlayingTrack, playback_state, player_section},
    transport::{TransportControl, TransportKind},
};

pub struct PlayerGroup {
    pub bus: String,
    pub name: NodeName,
    pub readings: PlayerReadings,
    pub indicators: ChildNodes<PlayerGroup>,
    pub press_states: PressStates<PlayerGroup, ()>,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum PlayerIndicatorMessage {
    Raise,
    Seek(SeekMessage),
    Command(Command),
    Quit,
    CancelQuit,
}

#[derive(Debug, Clone)]
pub enum PlayerMessage {
    Sampled(Box<SourceDelivery<MediaSource>>),
    Lyrics(LyricsQuery, Box<SourceDelivery<TrackLyricsSource>>),
    CommandRefused(<MediaSource as Source>::SourceError),
    ArtLoaded { url: String, handle: IconHandle },
    RaiseByMpris,
    Seek(SeekMessage),
    Indicator(KeyedChildEvent<PlayerIndicatorKey, PlayerIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<PlayerIndicatorKey, PlayerIndicatorMessage>> for PlayerMessage {
    fn from(event: KeyedChildEvent<PlayerIndicatorKey, PlayerIndicatorMessage>) -> Self {
        PlayerMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for PlayerMessage {
    fn from(message: NodeStateMessage) -> Self {
        PlayerMessage::State(message)
    }
}

impl Index<PlayerIndicatorKey> for PlayerGroup {
    type Output = dyn IndicatorNode<PlayerGroup>;

    fn index(&self, key: PlayerIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for PlayerGroup {
    type ChildKey = PlayerIndicatorKey;
    type Child = dyn IndicatorNode<PlayerGroup>;
    type ChildMessage = PlayerIndicatorMessage;
    type ChildInput<'parent> = PlayerInput<'parent>;
    type Message = PlayerMessage;

    fn child_keys(&self) -> impl Iterator<Item = PlayerIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for PlayerGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

pub(super) fn player_identity(bus: &str, durable: String) -> IndicatorGroupKey {
    IndicatorGroupKey {
        family: IndicatorGroupFamily::Media,
        instance: IndicatorGroupInstance::Session {
            durable: durable.into(),
            session: bus.to_owned().into(),
        },
    }
}

impl PlayerGroup {
    #[must_use]
    pub fn new(
        bus: String,
        group_key: IndicatorGroupKey,
        session_bus: BusLink<SessionBus>,
        system_bus: BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(group_key);
        let mut indicators = [
            TransportKind::Shuffle,
            TransportKind::Previous,
            TransportKind::PlayOrPause,
            TransportKind::Next,
            TransportKind::Loop,
        ]
        .into_iter()
        .fold(
            ChildNodes::default(),
            |indicators: ChildNodes<PlayerGroup>, kind| {
                indicators.quiet(
                    &state,
                    PlayerIndicatorKey::from(kind),
                    TransportControl::from(kind),
                )
            },
        )
        .quiet(&state, PlayerIndicatorKey::Track, PlayingTrack::default())
        .quiet(
            &state,
            PlayerIndicatorKey::Lyrics,
            TrackLyricLine::default(),
        )
        .quiet(
            &state,
            PlayerIndicatorKey::Position,
            SeekPosition::default(),
        )
        .quiet(&state, PlayerIndicatorKey::Stop, StopButton::default())
        .quiet(&state, PlayerIndicatorKey::Quit, QuitButton::default());
        [
            PlayerIndicatorKey::Track,
            PlayerIndicatorKey::Position,
            PlayerIndicatorKey::Quit,
        ]
        .into_iter()
        .for_each(|unpinnable| {
            indicators[unpinnable].state_mut().indicator_mut().pinning =
                IndicatorPinning::Unpinnable;
        });
        Self {
            session_bus,
            system_bus,
            name: NodeName::Named(mpris_player_name(&bus).to_owned().into()),
            bus,
            readings: PlayerReadings {
                media: LatestSourceValue::default(),
                lyrics: TrackLyricsLookup::Unqueried,
                cover_art: SessionCoverArt::NotLoaded,
                seek_bar: SeekBar::default(),
                quit_button: ConfirmButton::new(ConfirmPolicy::ConfirmFirst),
            },
            indicators,
            press_states: PressStates {
                current: |_group, input| match seek_offer(&input.readings.media) {
                    CommandOffer::Offered => PressOffer::Offered(()),
                    CommandOffer::NotOffered => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::Scroll,
                        does: "seek in the track",
                        respond: |_group: &PlayerGroup, (), _input, _config| {
                            GestureResponse::Scrolls(Rc::new(|delta| {
                                PlayerMessage::Seek(SeekMessage::Scroll(delta))
                            }))
                        },
                    }],
                )]),
            },
            state,
        }
    }

    fn input<'node>(&'node self, desktop_entries: &'node DesktopEntries) -> PlayerInput<'node> {
        PlayerInput {
            readings: &self.readings,
            desktop_entries,
        }
    }

    pub fn presence(&self) -> Presence {
        match NodeValue::from(&self.readings.media) {
            NodeValue::Fresh(media) | NodeValue::Stale(media) => match media.title {
                TrackTitle::Titled(_) => Presence::Listed,
                TrackTitle::Untitled => Presence::Unlisted,
            },
            NodeValue::Missing(_) if self.readings.media.failure().is_some() => Presence::Listed,
            NodeValue::Missing(_) => Presence::Unlisted,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, PlayerMessage> {
        let size = config.theme.font.icon_size_px;
        let Some(media) = self.readings.media.get() else {
            return IconGlyph::from(Phosphor::MusicNotes(Weight::Regular)).view(size, text_color);
        };
        let glyph = match SimpleIcon::titled(&media.identity) {
            Some(brand_icon) => IconGlyph::from(brand_icon),
            None => IconGlyph::from(Phosphor::MusicNotes(Weight::Regular)),
        };
        status_glyph(glyph, playback_state(media), size)
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, PlayerMessage> {
        NodeValue::from(&self.readings.media).view(config, |media| {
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
        desktop_entries: &'node DesktopEntries,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, PlayerMessage>> {
        self.indicators.menu_rows(
            self.input(desktop_entries),
            &self.state,
            config,
            clock,
            layout,
        )
    }

    pub fn view<'node>(
        &'node self,
        desktop_entries: &'node DesktopEntries,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, PlayerMessage> {
        let input = self.input(desktop_entries);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: self.icon_view(config),
                value: HeadlineValue::Shown(self.headline_view(config, clock)),
                gestures: match placement {
                    DrawPlacement::Handle(_) => NodeGestures::default(),
                    DrawPlacement::PanelItem
                    | DrawPlacement::GroupRow(_)
                    | DrawPlacement::IndicatorRow(_) => {
                        self.press_states.offered(self, input, config)
                    }
                },
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    pub fn card(
        &self,
        desktop_entries: &DesktopEntries,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        let input = self.input(desktop_entries);
        match self.indicators.named_card(row, input, config, clock) {
            CardOffer::Card(indicator_card) => CardOffer::Card(indicator_card),
            CardOffer::NoCard => CardOffer::Card(
                self.press_states
                    .offered(self, input, config)
                    .hover_card([player_section(&self.readings.media)]),
            ),
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<PlayerMessage> {
        let Some(media) = self.readings.media.get() else {
            return Subscription::none();
        };
        let lyrics_live = self
            .indicators
            .liveness(PlayerIndicatorKey::Lyrics, &self.state)
            != Liveness::Closed;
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
