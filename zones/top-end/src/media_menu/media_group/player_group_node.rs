use std::{borrow::Cow, rc::Rc, time::Instant};

use corredo::{
    popovers::{MenuRow, MenuRowContent, MenuRowEmphasis},
    press_actions::ConfirmPress,
    value_controls::SeekMessage,
};
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Row, row},
};
use sottomano_panel_nodes::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        node_tree::{
            DrawPlacement, GestureResponse, Liveness, NodeAction, NodeGesture, NodeGestures,
            NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
        },
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::{background_work::read_once_subscription, clock::Clock},
    hover_cards::{
        MouseGesture,
        latest_source_value::{CommandOutcome, LatestSourceValue},
    },
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    desktop_windows_apps::window_edge_placement::WindowOwner,
    media_playback_audio::{
        lrclib_synced_lyrics::TrackLyrics,
        mpris_players::{Command, CoverArtUrl, Status},
    },
    system_protocol_clients::dbus_desktop_buses::{OnBus, OwnerProcess},
};
use sottomano_toml_config::{Config, panel_menus::media_menu::media_lyrics::LrclibLookup};

use super::{
    lyrics::TrackLyricsLookup,
    player_commands::{raise_by_mpris, send},
    player_group::{CoverArt, PlayerGroup, PlayerHeaderFromParent, PlayerMessage, SessionCoverArt},
    seek_position::{SeekAvailability, SeekPositionMessage, seek_by},
    session_buttons::{QuitButton, QuitMessage, StopButton, StopMessage},
    track::{PlayingTrackMessage, cover_art_load},
    transport::TransportMessage,
};

impl PlayerGroup {
    fn follow_media(&mut self, now: Instant) -> Task<PlayerMessage> {
        let Some(media) = self.media.get() else {
            return Task::none();
        };
        self.seek_bar.player_reported(media, now);
        if let SessionCoverArt::Loaded(art) = self.row_input().cover_art
            && !matches!(&media.art_url, CoverArtUrl::Advertised(shown) if *shown == art.url)
        {
            self.cover_art = SessionCoverArt::NotLoaded;
        }
        let wanted_query = media.lyrics_query();
        let query_held = match self.row_input().lyrics {
            TrackLyricsLookup::Queried { query, .. } => wanted_query.as_ref() == Some(query),
            TrackLyricsLookup::Unqueried => wanted_query.is_none(),
        };
        if !query_held {
            self.lyrics = match wanted_query {
                Some(query) => TrackLyricsLookup::Queried {
                    query,
                    lyrics: LatestSourceValue::default(),
                },
                None => TrackLyricsLookup::Unqueried,
            };
        }
        match cover_art_load(media, self.row_input().cover_art) {
            Some(art_load) => art_load,
            None => Task::none(),
        }
    }

    fn raised_window(&self) -> NodeAction<PlayerMessage> {
        let Some(media) = self.media.get() else {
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

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PlayerMessage> {
        let transport_actions: Vec<NodeAction<PlayerMessage>> = self
            .transport_controls
            .iter_mut()
            .map(|control| {
                let kind = control.kind;
                control
                    .update(
                        TransportMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(move |message| PlayerMessage::Transport(kind, message))
            })
            .collect();
        NodeAction::Batch(
            [
                self.track
                    .update(
                        PlayingTrackMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(PlayerMessage::Track),
                self.lyrics_line
                    .update(message.clone(), config, clock, &self.state)
                    .map(PlayerMessage::LyricsLine),
                self.seek_position
                    .update(
                        SeekPositionMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(PlayerMessage::SeekPosition),
                self.stop
                    .update(
                        StopMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(PlayerMessage::Stop),
                self.quit
                    .update(
                        QuitMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(PlayerMessage::Quit),
            ]
            .into_iter()
            .chain(transport_actions)
            .collect(),
        )
    }
}

impl PanelNode for PlayerGroup {
    type Message = PlayerMessage;
    type FromParent<'parent> = PlayerHeaderFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PlayerMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name.to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(self.headline_view(config, clock))
                        .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let lent = self.row_input();
                let pinned = |pin: PinState| pin == PinState::Pinned;
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(self.icon_view(config))
                        .value(self.headline_view(config, clock))
                        .pressed_by(self.gestures(config, from_parent))
                        .group_view(&self.state, config)
                });
                let track = pinned(self.track.state.effective_pin(&self.state)).then(|| {
                    self.track
                        .view(
                            config,
                            clock,
                            placement,
                            self.track_input(from_parent.desktop_entries),
                            &self.state,
                        )
                        .map(PlayerMessage::Track)
                });
                let media_rows: Vec<Element<'node, PlayerMessage>> = match self.media.get() {
                    Some(media) => {
                        let listed = |pin: PinState, presence: Presence| {
                            pinned(pin) && presence == Presence::Listed
                        };
                        let lyrics = listed(
                            self.lyrics_line.state.effective_pin(&self.state),
                            self.presence_of_lyrics_line(),
                        )
                        .then(|| {
                            self.lyrics_line
                                .view(config, clock, placement, lent, &self.state)
                                .map(PlayerMessage::LyricsLine)
                        });
                        let seek = listed(
                            self.seek_position.state.effective_pin(&self.state),
                            self.presence_of_seek_position(media, clock.instant),
                        )
                        .then(|| {
                            self.seek_position
                                .view(config, clock, placement, lent, &self.state)
                                .map(PlayerMessage::SeekPosition)
                        });
                        let transports = self
                            .transport_controls
                            .iter()
                            .filter(|control| {
                                listed(
                                    control.state.effective_pin(&self.state),
                                    control.presence(media),
                                )
                            })
                            .map(|control| {
                                let kind = control.kind;
                                control
                                    .view(config, clock, placement, lent, &self.state)
                                    .map(move |message| PlayerMessage::Transport(kind, message))
                            });
                        let stop = listed(
                            self.stop.state.effective_pin(&self.state),
                            StopButton::presence(media),
                        )
                        .then(|| {
                            self.stop
                                .view(config, clock, placement, lent, &self.state)
                                .map(PlayerMessage::Stop)
                        });
                        let quit = listed(
                            self.quit.state.effective_pin(&self.state),
                            QuitButton::presence(media),
                        )
                        .then(|| {
                            self.quit
                                .view(config, clock, placement, lent, &self.state)
                                .map(PlayerMessage::Quit)
                        });
                        lyrics
                            .into_iter()
                            .chain(seek)
                            .chain(transports)
                            .chain(stop)
                            .chain(quit)
                            .collect()
                    }
                    None => Vec::new(),
                };
                Row::with_children(headline.into_iter().chain(track).chain(media_rows))
                    .align_y(Alignment::Center)
                    .into()
            }
            DrawPlacement::Handle(_) => {
                row![self.icon_view(config), self.headline_view(config, clock)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into()
            }
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, PlayerMessage> {
        match from_parent.seek {
            SeekAvailability::Seekable => NodeGestures {
                gestures: vec![NodeGesture {
                    gesture: MouseGesture::Scroll,
                    does: Cow::Borrowed("seek in the track"),
                    response: GestureResponse::Scrolls(Rc::new(|delta| {
                        PlayerMessage::SeekPosition(SeekPositionMessage::Seek(SeekMessage::Scroll(
                            delta,
                        )))
                    })),
                }],
            },
            SeekAvailability::Fixed => NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        message: PlayerMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PlayerMessage> {
        match message {
            PlayerMessage::Sampled(delivery) => {
                self.media.receive_pushed(delivery);
                self.follow_media(clock.instant).into()
            }
            PlayerMessage::Lyrics(delivered_query, delivery) => {
                if let TrackLyricsLookup::Queried { query, lyrics } = &mut self.lyrics
                    && *query == delivered_query
                {
                    lyrics.receive_read_once(delivery);
                }
                NodeAction::None
            }
            PlayerMessage::CommandRefused(refusal) => {
                self.media
                    .apply_command(CommandOutcome::Refused { refusal });
                NodeAction::None
            }
            PlayerMessage::ArtLoaded { url, handle } => {
                let still_shown = self.media.get().is_some_and(|media| {
                    matches!(&media.art_url, CoverArtUrl::Advertised(shown) if *shown == url)
                });
                if still_shown {
                    self.cover_art = SessionCoverArt::Loaded(CoverArt { url, handle });
                }
                NodeAction::None
            }
            PlayerMessage::RaiseByMpris => match self.media.get() {
                Some(media) => raise_by_mpris(&self.session_bus, media).into(),
                None => NodeAction::None,
            },
            PlayerMessage::Track(PlayingTrackMessage::Raise) => self.raised_window(),
            PlayerMessage::Track(message) => self
                .track
                .update(message, config, clock, &self.state)
                .map(PlayerMessage::Track),
            PlayerMessage::LyricsLine(message) => self
                .lyrics_line
                .update(message, config, clock, &self.state)
                .map(PlayerMessage::LyricsLine),
            PlayerMessage::SeekPosition(SeekPositionMessage::Seek(seek)) => {
                let Some(media) = self.media.get() else {
                    return NodeAction::None;
                };
                seek_by(
                    &self.session_bus,
                    &mut self.seek_bar,
                    media,
                    seek,
                    clock.instant,
                )
                .into()
            }
            PlayerMessage::SeekPosition(message) => self
                .seek_position
                .update(message, config, clock, &self.state)
                .map(PlayerMessage::SeekPosition),
            PlayerMessage::Transport(_, TransportMessage::Pressed(command)) => {
                send(&self.session_bus, &self.bus, command).into()
            }
            PlayerMessage::Transport(kind, message) => {
                let Some(control) = self
                    .transport_controls
                    .iter_mut()
                    .find(|control| control.kind == kind)
                else {
                    return NodeAction::None;
                };
                control
                    .update(message, config, clock, &self.state)
                    .map(move |message| PlayerMessage::Transport(kind, message))
            }
            PlayerMessage::Stop(StopMessage::Pressed) => {
                send(&self.session_bus, &self.bus, Command::Stop).into()
            }
            PlayerMessage::Stop(message) => self
                .stop
                .update(message, config, clock, &self.state)
                .map(PlayerMessage::Stop),
            PlayerMessage::Quit(QuitMessage::Quit) => match self.quit.quit_button.press() {
                ConfirmPress::Armed => NodeAction::None,
                ConfirmPress::Fire => send(&self.session_bus, &self.bus, Command::Quit).into(),
            },
            PlayerMessage::Quit(message) => self
                .quit
                .update(message, config, clock, &self.state)
                .map(PlayerMessage::Quit),
            PlayerMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            PlayerMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<PlayerMessage> {
        let Some(media) = self.media.get() else {
            return Subscription::none();
        };
        let lyrics_live = self.lyrics_line.state.liveness(&self.state) != Liveness::Closed;
        let lookup_enabled =
            config.panel_menus.media.media.lyrics.lrclib_lookup == LrclibLookup::Enabled;
        match self.row_input().lyrics {
            TrackLyricsLookup::Queried { query, lyrics }
                if lyrics.get().is_none()
                    && lyrics_live
                    && lookup_enabled
                    && media.status == Status::Playing =>
            {
                self.system_bus
                    .subscription(|bus| {
                        let subscription_key = query.clone();
                        let query = subscription_key.clone();
                        read_once_subscription::<TrackLyrics>(OnBus { bus, inputs: query })
                            .with(subscription_key)
                    })
                    .map(|(key, fetch)| PlayerMessage::Lyrics(key, fetch))
            }
            TrackLyricsLookup::Queried { .. } | TrackLyricsLookup::Unqueried => {
                Subscription::none()
            }
        }
    }
}
