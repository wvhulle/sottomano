use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_surfaces::{
    background_runtime::background_work::{SourceDelivery, source_subscription},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    media_playback_audio::mpris_players::{MediaSource, PlayerBusOwnersSource},
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};
mod lyrics;
mod player_commands;
mod player_group;
mod player_readings;
mod player_updates;
mod seek_position;
mod session_buttons;
mod track;
mod transport;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, Presence, RestoredStates,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::mpris_players::{
        Media, PlayerBusOwner, PlayerBusOwners, TrackTitle, mpris_player_name,
    },
};
use sottomano_toml_config::Config;

use self::player_group::player_identity;
pub use self::player_group::{PlayerGroup, PlayerIndicatorMessage, PlayerInput, PlayerMessage};

#[derive(Default)]
pub struct MediaPlayers {
    pub player_owners: LatestSourceValue<PlayerBusOwnersSource>,
    pub players: BTreeMap<String, PlayerGroup>,
    pub stored: RestoredStates,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum MediaPlayersMessage {
    Discovered(Result<PlayerBusOwners, <PlayerBusOwnersSource as Source>::SourceError>),
    Instance(String, PlayerMessage),
    Shared(NodeStateMessage),
}

fn instance_message(
    bus: String,
) -> impl Fn(PlayerMessage) -> MediaPlayersMessage + Clone + Send + 'static {
    move |message| MediaPlayersMessage::Instance(bus.clone(), message)
}

impl MediaPlayers {
    fn listed_player_owners(&self) -> impl Iterator<Item = &PlayerBusOwner> {
        self.player_owners
            .get()
            .into_iter()
            .flat_map(|player_owners| &player_owners.listed_players)
    }

    fn reconcile_names(&mut self) {
        let titled_identities = self
            .players
            .values()
            .filter_map(|player| player.readings.media.get())
            .filter(|media| matches!(media.title, TrackTitle::Titled(_)))
            .map(|media| media.identity.clone());
        let mut numbered_names = NodeName::numbered_namesakes(titled_identities).into_iter();
        self.players.iter_mut().for_each(|(bus, player)| {
            player.name = match player.readings.media.get() {
                Some(Media {
                    title: TrackTitle::Titled(_),
                    ..
                }) => numbered_names
                    .next()
                    .expect("one numbered name per titled player"),
                Some(_) | None => NodeName::Named(mpris_player_name(bus).to_owned().into()),
            };
        });
    }

    fn discovered_player(
        &mut self,
        bus: String,
        delivery: Box<SourceDelivery<MediaSource>>,
        clock: Clock,
    ) -> NodeAction<MediaPlayersMessage> {
        if !self.listed_player_owners().any(|owner| owner.bus == bus) {
            return NodeAction::None;
        }
        let durable = match delivery.as_ref() {
            Ok(media) => media.identity.clone(),
            Err(_) => mpris_player_name(&bus).to_owned(),
        };
        let mut player = PlayerGroup::new(
            bus.clone(),
            player_identity(&bus, durable),
            self.session_bus.clone(),
            self.system_bus.clone(),
        );
        let restored = match &self.stored {
            RestoredStates::Restored(stored) => player.update(
                PlayerMessage::State(NodeStateMessage::Restore(stored.clone())),
                clock,
            ),
            RestoredStates::Unrestored => NodeAction::None,
        };
        let sampled = player.update(PlayerMessage::Sampled(delivery), clock);
        self.players.insert(bus.clone(), player);
        NodeAction::Batch(vec![restored, sampled]).map(instance_message(bus))
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        desktop_entries: &'node DesktopEntries,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, MediaPlayersMessage>> {
        self.players
            .iter()
            .filter(|(_, player)| player.presence() == Presence::Listed)
            .map(|(bus, player)| {
                CascadeGroup::with_rows_when_open(
                    player.state.key.clone(),
                    player.view(
                        desktop_entries,
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                    ),
                    open_submenus,
                    || player.rows_view(desktop_entries, config, clock, layout),
                )
                .map(instance_message(bus.clone()))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        group_key: &IndicatorGroupKey,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        desktop_entries: &DesktopEntries,
    ) -> CardOffer {
        match self
            .players
            .values()
            .find(|player| player.state.key == *group_key)
        {
            Some(player) => player.card(desktop_entries, row, config, clock),
            None => CardOffer::NoCard,
        }
    }
}

impl Index<String> for MediaPlayers {
    type Output = PlayerGroup;

    fn index(&self, bus: String) -> &Self::Output {
        &self.players[&bus]
    }
}

impl Display for MediaPlayers {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Media.title())
    }
}

impl PanelNode for MediaPlayers {
    type ChildKey = String;
    type Child = PlayerGroup;
    type ChildMessage = PlayerMessage;
    type ChildInput<'parent> = &'parent DesktopEntries;
    type Message = MediaPlayersMessage;

    fn child_keys(&self) -> impl Iterator<Item = String> {
        self.players.keys().cloned()
    }
}

impl MediaPlayers {
    #[must_use]
    pub fn view<'node>(
        &'node self,
        desktop_entries: &'node DesktopEntries,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, MediaPlayersMessage> {
        let place = placement;
        let player_views = self
            .players
            .iter()
            .filter(|(_, player)| player.presence() == Presence::Listed)
            .map(move |(bus, player)| {
                let player_place = match place {
                    DrawPlacement::IndicatorRow(layout) => DrawPlacement::GroupRow(layout),
                    DrawPlacement::GroupRow(_)
                    | DrawPlacement::PanelItem
                    | DrawPlacement::Handle(_) => place,
                };
                player
                    .view(desktop_entries, config, clock, player_place)
                    .map(instance_message(bus.clone()))
            });
        match place {
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(player_views).into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => Row::with_children(player_views)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    pub fn update(
        &mut self,
        message: MediaPlayersMessage,
        clock: Clock,
    ) -> NodeAction<MediaPlayersMessage> {
        let action = match message {
            MediaPlayersMessage::Discovered(delivery) => {
                self.player_owners.receive(delivery, clock);
                let listed_buses: Vec<String> = self
                    .listed_player_owners()
                    .map(|owner| owner.bus.clone())
                    .collect();
                self.players.retain(|bus, _| listed_buses.contains(bus));
                NodeAction::None
            }
            MediaPlayersMessage::Instance(bus, message) => match self.players.get_mut(&bus) {
                Some(player) => player.update(message, clock).map(instance_message(bus)),
                None => match message {
                    PlayerMessage::Sampled(delivery) => {
                        self.discovered_player(bus, delivery, clock)
                    }
                    _ => NodeAction::None,
                },
            },
            MediaPlayersMessage::Shared(shared) => {
                self.session_bus.adopt(&shared);
                self.system_bus.adopt(&shared);

                let restore = shared;
                self.stored.update(&restore);
                NodeAction::Batch(
                    self.players
                        .iter_mut()
                        .map(|(bus, player)| {
                            player
                                .update(PlayerMessage::State(restore.clone()), clock)
                                .map(instance_message(bus.clone()))
                        })
                        .collect(),
                )
            }
        };
        self.reconcile_names();
        action
    }

    pub fn subscription(&self, config: &Config) -> Subscription<MediaPlayersMessage> {
        let player_samples = self.listed_player_owners().map(|owner| {
            self.session_bus
                .subscription(|bus| {
                    source_subscription(MediaSource {
                        session_bus: bus,
                        player: owner.clone(),
                    })
                    .with(owner.clone())
                })
                .map(|(owner, delivery)| {
                    MediaPlayersMessage::Instance(
                        owner.bus,
                        PlayerMessage::Sampled(Box::new(delivery)),
                    )
                })
        });
        let instance_feeds = self.players.iter().map(|(bus, player)| {
            player
                .subscription(config)
                .with(bus.clone())
                .map(|(bus, message)| MediaPlayersMessage::Instance(bus, message))
        });
        Subscription::batch(
            [self
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(PlayerBusOwnersSource { session_bus })
                })
                .map(MediaPlayersMessage::Discovered)]
            .into_iter()
            .chain(player_samples)
            .chain(instance_feeds),
        )
    }
}
