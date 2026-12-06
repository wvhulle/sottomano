use sottomano_surfaces::indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupInstance};
use sottomano_system_readings::media_playback_audio::mpris_players::mpris_player_name;

use crate::group_indicators::snapshot_absence::AbsenceCause;
mod player_failure_row;
use self::player_failure_row::PlayerFailureRow;
mod player_row;
use std::{
    collections::{BTreeMap, HashMap},
    time::Instant,
};

use corredo::{
    press_actions::{ConfirmButton, ConfirmPolicy, ConfirmPress},
    value_controls::SeekMessage,
};
use iced::{Element, Subscription, Task};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    icon_catalog::icon_handle::IconHandle,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::{
        lrclib_synced_lyrics::{LyricsQuery, TrackLyrics},
        mpris_players::{Command, CoverArtUrl, Media, PlayerBusOwner, PlayerBusOwners, TrackTitle},
    },
};
use sottomano_toml_config::Config;

use self::player_row::PlayerRow;
use crate::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
        subscribed_snapshot::{CommandOutcome, SubscribedSnapshot},
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::{
        menu_routing::PanelMenusMessage,
        menu_update::{MenuUpdate, ShellRequest},
    },
};

mod lyrics_indicator;
mod media_source_subscriptions;
mod player_commands;
mod player_failure_group;
mod player_group;
mod seek_indicator;
mod session_button_indicator;
mod track_indicator;
mod transport_indicator;

use self::{
    lyrics_indicator::lyrics_row,
    player_commands::{raise, raise_by_mpris, send},
    player_failure_group::unreadable_player_glyph,
    player_group::{player_group_identity, player_headline, player_rows},
    seek_indicator::{SeekAvailability, SeekBar, seek_by},
    track_indicator::cover_art_load,
};

const RAISE_PLAYER_HINT: &str = "bring the player's window forward";

#[derive(Default)]
pub struct MediaGroup {
    player_owners: SubscribedSnapshot<PlayerBusOwners>,
    player_snapshots: BTreeMap<String, SubscribedSnapshot<Media>>,
    sessions: HashMap<String, PlayerSession>,
    lyrics_snapshots: HashMap<LyricsQuery, SubscribedSnapshot<TrackLyrics>>,
}

pub struct PlayerSession {
    cover_art: SessionCoverArt,
    seek_bar: SeekBar,
    quit_button: ConfirmButton,
}

impl Default for PlayerSession {
    fn default() -> Self {
        Self {
            cover_art: SessionCoverArt::NotLoaded,
            seek_bar: SeekBar::default(),
            quit_button: ConfirmButton::new(ConfirmPolicy::ConfirmFirst),
        }
    }
}

struct CoverArt {
    url: String,
    handle: IconHandle,
}

enum SessionCoverArt {
    NotLoaded,
    Loaded(CoverArt),
}

#[derive(Debug)]
pub enum MediaMessage {
    PlayerOwners(SnapshotDelivery<PlayerBusOwners>),
    PlayerSample {
        bus: String,
        delivery: Box<SnapshotDelivery<Media>>,
    },
    CommandRefused {
        bus: String,
        refusal: Box<zbus::Error>,
    },
    LyricsIndicator {
        query: LyricsQuery,
        delivery: SnapshotDelivery<TrackLyrics>,
    },
    ArtLoaded {
        bus: String,
        url: String,
        handle: IconHandle,
    },
    ProgressAdvanced,
    PlayerFallback(MediaInteraction),
}

#[derive(Debug, Clone)]
pub enum MediaInteraction {
    Player {
        bus: String,
        interaction: PlayerInteraction,
    },
}

#[derive(Debug, Clone)]
pub enum PlayerInteraction {
    Command(Command),
    Seek(SeekMessage),
    Quit,
    CancelQuit,
    RaiseByMpris,
}

pub enum Action {
    Run(Task<MediaMessage>),
    FocusAppWindow(AppWindowFocus<MediaMessage>),
}

impl From<Action> for MenuUpdate<MediaMessage> {
    fn from(action: Action) -> Self {
        match action {
            Action::Run(task) => task.into(),
            Action::FocusAppWindow(focus) => ShellRequest::FocusAppWindow(focus).into(),
        }
    }
}

fn player_interaction(bus: &str, interaction: PlayerInteraction) -> MediaInteraction {
    MediaInteraction::Player {
        bus: bus.to_owned(),
        interaction,
    }
}

fn player_fallback_message(bus: &str, interaction: PlayerInteraction) -> MediaMessage {
    MediaMessage::PlayerFallback(player_interaction(bus, interaction))
}

fn lifted_to_player<'view>(
    bus: &'view str,
    element: Element<'view, PlayerInteraction>,
) -> Element<'view, GroupEvent> {
    element.map(move |interaction| GroupEvent::from(player_interaction(bus, interaction)))
}

impl MediaGroup {
    fn track_lyrics(&self, media: &Media) -> Option<&SubscribedSnapshot<TrackLyrics>> {
        self.lyrics_snapshots.get(&media.lyrics_query()?)
    }

    fn listed_player_owners(&self) -> impl Iterator<Item = &PlayerBusOwner> {
        self.player_owners
            .get()
            .into_iter()
            .flat_map(|player_owners| &player_owners.listed_players)
    }

    fn all_players(&self) -> impl Iterator<Item = &Media> {
        self.player_snapshots
            .values()
            .filter_map(SubscribedSnapshot::get)
    }

    fn player(&self, bus: &str) -> Option<&Media> {
        self.player_snapshots.get(bus)?.get()
    }

    fn titled_players(&self) -> Vec<&Media> {
        let mut titled: Vec<&Media> = self
            .all_players()
            .filter(|media| matches!(media.title, TrackTitle::Titled(_)))
            .collect();
        titled.sort_by(|left, right| left.bus.cmp(&right.bus));
        titled
    }

    fn player_group_title(&self, media: &Media) -> IndicatorGroupTitle {
        let earlier_namesakes = self
            .titled_players()
            .into_iter()
            .take_while(|other| other.bus != media.bus)
            .filter(|other| other.identity == media.identity)
            .count();
        IndicatorGroupTitle::numbered_from_second(media.identity.clone(), earlier_namesakes)
    }

    pub fn update(&mut self, msg: MediaMessage, clock: Clock) -> Action {
        match msg {
            MediaMessage::LyricsIndicator { query, delivery } => {
                self.lyrics_snapshots
                    .entry(query)
                    .or_default()
                    .receive(delivery, clock);
            }
            MediaMessage::ProgressAdvanced => {}
            MediaMessage::PlayerOwners(delivery) => {
                self.player_owners.receive(delivery, clock);
                self.follow_player_owners(clock.instant);
            }
            MediaMessage::PlayerSample { bus, delivery } => {
                let Some(player_snapshot) = self.player_snapshots.get_mut(&bus) else {
                    return Action::Run(Task::none());
                };
                player_snapshot.receive(*delivery, clock);
                self.follow_players(clock.instant);
                return Action::Run(self.art_loads());
            }
            MediaMessage::CommandRefused { bus, refusal } => {
                if let Some(player_snapshot) = self.player_snapshots.get_mut(&bus) {
                    player_snapshot.apply_command(CommandOutcome::Refused { refusal: *refusal });
                }
            }
            MediaMessage::ArtLoaded { bus, url, handle } => {
                let still_shown = self
                    .player(&bus)
                    .is_some_and(|media| {
                        matches!(&media.art_url, CoverArtUrl::Advertised(shown) if *shown == url)
                    });
                if still_shown && let Some(session) = self.sessions.get_mut(&bus) {
                    session.cover_art = SessionCoverArt::Loaded(CoverArt { url, handle });
                }
            }
            MediaMessage::PlayerFallback(fallback_interaction) => {
                return self.interact(fallback_interaction, clock);
            }
        }
        Action::Run(Task::none())
    }

    pub fn interact(&mut self, interaction: MediaInteraction, clock: Clock) -> Action {
        let MediaInteraction::Player {
            bus,
            interaction: player_interaction,
        } = interaction;
        self.update_player(&bus, player_interaction, clock)
    }

    fn follow_player_owners(&mut self, now: Instant) {
        let listed_buses: Vec<String> = self
            .listed_player_owners()
            .map(|player| player.bus.clone())
            .collect();
        self.player_snapshots
            .retain(|bus, _| listed_buses.contains(bus));
        for bus in listed_buses {
            self.player_snapshots.entry(bus).or_default();
        }
        self.follow_players(now);
    }

    fn follow_players(&mut self, now: Instant) {
        let player_snapshots = &self.player_snapshots;
        self.sessions
            .retain(|bus, _| player_snapshots.contains_key(bus));
        let current_queries: Vec<LyricsQuery> =
            self.all_players().filter_map(Media::lyrics_query).collect();
        self.lyrics_snapshots
            .retain(|query, _| current_queries.contains(query));
        for (bus, player_snapshot) in &self.player_snapshots {
            let session = self.sessions.entry(bus.clone()).or_default();
            let Some(media) = player_snapshot.get() else {
                continue;
            };
            session.seek_bar.player_reported(media, now);
            if let SessionCoverArt::Loaded(art) = &session.cover_art
                && !matches!(&media.art_url, CoverArtUrl::Advertised(shown) if *shown == art.url)
            {
                session.cover_art = SessionCoverArt::NotLoaded;
            }
        }
    }

    fn update_player(&mut self, bus: &str, interaction: PlayerInteraction, clock: Clock) -> Action {
        let (Some(media), Some(session)) = (self.player(bus).cloned(), self.sessions.get_mut(bus))
        else {
            return Action::Run(Task::none());
        };
        let task = match interaction {
            PlayerInteraction::Command(Command::Raise) => return raise(&media),
            PlayerInteraction::RaiseByMpris => raise_by_mpris(&media),
            PlayerInteraction::Command(command) => send(&media, command),
            PlayerInteraction::Seek(seek) => seek_by(session, &media, seek, clock.instant),
            PlayerInteraction::CancelQuit => {
                session.quit_button.disarm();
                Task::none()
            }
            PlayerInteraction::Quit => match session.quit_button.press() {
                ConfirmPress::Armed => Task::none(),
                ConfirmPress::Fire => send(&media, Command::Quit),
            },
        };
        Action::Run(task)
    }

    fn art_loads(&self) -> Task<MediaMessage> {
        Task::batch(
            self.player_snapshots
                .iter()
                .filter_map(|(bus, player_snapshot)| {
                    cover_art_load(player_snapshot.get()?, self.sessions.get(bus)?)
                }),
        )
    }
}

#[derive(Clone, Copy)]
pub struct PlayerGroupNode<'model> {
    pub media_group: &'model MediaGroup,
    pub player_snapshot: &'model SubscribedSnapshot<Media>,
    pub media: &'model Media,
    pub session: &'model PlayerSession,
    pub desktop_entries: &'model DesktopEntries,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> PlayerGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        player_group_identity(self.media, self.media.bus.as_str())
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        self.media_group.player_group_title(self.media)
    }

    fn header(&self, clock: Clock) -> IndicatorGroupHeader<'model> {
        let media = self.media;
        let bus = media.bus.as_str();
        let player_header = IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            player_headline(clock, self.player_snapshot, media),
        );
        match SeekBar::seek_availability(media, clock.instant) {
            SeekAvailability::Seekable => {
                player_header.forwards_scroll("seek in the track", move |delta| {
                    player_interaction(bus, PlayerInteraction::Seek(SeekMessage::Scroll(delta)))
                })
            }
            SeekAvailability::Fixed => player_header,
        }
    }
}

impl<'model> PanelNode<'model> for PlayerGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.media_group.progress_tick()
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let config = self.config;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        player_rows(
            config,
            clock,
            group.player_snapshot,
            group.media,
            group.session,
            group
                .media_group
                .track_lyrics(group.media)
                .and_then(|lyrics_snapshot| {
                    lyrics_row(config, lyrics_snapshot, group.media, clock.instant)
                })
                .into_iter()
                .collect(),
            group.desktop_entries,
        )
        .into_iter()
        .map(|indicator| Box::new(PlayerRow { group, indicator }) as BoxedNode<'model>)
        .chain(headline_card_sources)
        .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

#[derive(Clone, Copy)]
pub struct PlayerFailureNode<'model> {
    pub bus: &'model str,
    pub read_failure: &'model AbsenceCause<Media>,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> PlayerFailureNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity {
            family: IndicatorGroupFamily::Media,
            instance: IndicatorGroupInstance::Session {
                durable: mpris_player_name(self.bus).to_owned().into(),
                session: self.bus.to_owned().into(),
            },
        }
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::Named(mpris_player_name(self.bus).to_owned().into())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            self.read_failure.indicator(unreadable_player_glyph()),
        )
    }
}

impl<'model> PanelNode<'model> for PlayerFailureNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        [group.read_failure.indicator(unreadable_player_glyph())]
            .into_iter()
            .map(|indicator| Box::new(PlayerFailureRow { group, indicator }) as BoxedNode<'model>)
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

impl MediaGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
        desktop_entries: &'model DesktopEntries,
    ) -> Vec<BoxedNode<'model>> {
        self.player_snapshots
            .iter()
            .filter_map(move |(bus, player_snapshot)| {
                let session = self.sessions.get(bus)?;
                if let Some(read_failure) = player_snapshot.failure() {
                    return Some(Box::new(PlayerFailureNode {
                        bus,
                        read_failure,
                        config,
                        node_states,
                    }) as BoxedNode<'model>);
                }
                let media = player_snapshot
                    .get()
                    .filter(|media| matches!(media.title, TrackTitle::Titled(_)))?;
                Some(Box::new(PlayerGroupNode {
                    media_group: self,
                    player_snapshot,
                    media,
                    session,
                    desktop_entries,
                    config,
                    node_states,
                }) as BoxedNode<'model>)
            })
            .collect()
    }
}
