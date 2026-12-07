use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::{
    SessionBus, SystemBus,
};

use crate::group_indicators::node_tree::BusLink;
mod lyrics;
mod player_commands;
mod player_group;
mod player_group_node;
mod seek_position;
mod session_buttons;
mod track;
mod transport;

use std::collections::BTreeMap;

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::mpris_players::{
        Media, PlayerBusOwner, PlayerBusOwners, TrackTitle, mpris_player_name,
    },
    system_protocol_clients::dbus_desktop_buses::OnBus,
};
use sottomano_toml_config::Config;

use self::player_group::player_identity;
pub use self::player_group::{PlayerGroup, PlayerMessage};
use crate::group_indicators::{
    node_tree::{
        CascadeGroup, NodeAction, NodeCard, NodeFeed, NodePlace, NodeStateMessage, PanelNode,
        Presence, RestoredStates,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

#[derive(Default)]
pub struct MediaPlayers {
    pub player_owners: SubscribedSnapshot<PlayerBusOwners>,
    pub players: BTreeMap<String, PlayerGroup>,
    pub stored: RestoredStates,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum MediaPlayersMessage {
    Discovered(SnapshotDelivery<PlayerBusOwners>),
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
        delivery: SnapshotDelivery<Media>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MediaPlayersMessage> {
        if !self.listed_player_owners().any(|owner| owner.bus == bus) {
            return NodeAction::None;
        }
        let durable = match &delivery {
            SnapshotDelivery::SnapshotDelivered {
                snapshot_fetch: Ok(media),
                ..
            } => media.identity.clone(),
            SnapshotDelivery::SnapshotDelivered { .. }
            | SnapshotDelivery::SourceUnavailable
            | SnapshotDelivery::SnapshotUnchanged => mpris_player_name(&bus).to_owned(),
        };
        let mut player = PlayerGroup::new(
            bus.clone(),
            player_identity(&bus, durable),
            self.system_bus.clone(),
        );
        let restored = match &self.stored {
            RestoredStates::Restored(stored) => player.update(
                PlayerMessage::State(NodeStateMessage::Restore(stored.clone())),
                config,
                clock,
            ),
            RestoredStates::Unrestored => NodeAction::None,
        };
        let sampled = player.update(PlayerMessage::Sampled(delivery), config, clock);
        self.players.insert(bus.clone(), player);
        NodeAction::Batch(vec![restored, sampled]).map(instance_message(bus))
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, MediaPlayersMessage>> {
        self.players
            .iter()
            .filter(|(_, player)| player.presence() == Presence::Listed)
            .map(|(bus, player)| {
                CascadeGroup {
                    identity: player.state.identity.clone(),
                    header: player.view(
                        config,
                        clock,
                        player.header_input(NodePlace::MenuHeader(layout), clock),
                    ),
                    rows: player.rows_view(config, clock, layout),
                }
                .map(instance_message(bus.clone()))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        identity: &IndicatorGroupIdentity,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        desktop_entries: &DesktopEntries,
    ) -> NodeCard {
        match self
            .players
            .values()
            .find(|player| player.state.identity == *identity)
        {
            Some(player) => player.card(row, config, clock, desktop_entries),
            None => NodeCard::default(),
        }
    }
}

impl PanelNode for MediaPlayers {
    type Message = MediaPlayersMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, MediaPlayersMessage> {
        let player_views = self
            .players
            .iter()
            .filter(|(_, player)| player.presence() == Presence::Listed)
            .map(move |(bus, player)| {
                let player_place = match place {
                    NodePlace::MenuRow(layout) => NodePlace::MenuHeader(layout),
                    NodePlace::MenuHeader(_) | NodePlace::PanelItem | NodePlace::Handle(_) => place,
                };
                player
                    .view(config, clock, player.header_input(player_place, clock))
                    .map(instance_message(bus.clone()))
            });
        match place {
            NodePlace::MenuRow(_) | NodePlace::MenuHeader(_) => {
                Column::with_children(player_views).into()
            }
            NodePlace::PanelItem | NodePlace::Handle(_) => Row::with_children(player_views)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: MediaPlayersMessage,
        config: &Config,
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
                Some(player) => player
                    .update(message, config, clock)
                    .map(instance_message(bus)),
                None => match message {
                    PlayerMessage::Sampled(delivery) => {
                        self.discovered_player(bus, delivery, config, clock)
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
                                .update(PlayerMessage::State(restore.clone()), config, clock)
                                .map(instance_message(bus.clone()))
                        })
                        .collect(),
                )
            }
        };
        self.reconcile_names();
        action
    }

    fn subscription(&self, config: &Config) -> Subscription<MediaPlayersMessage> {
        let player_samples = self.listed_player_owners().map(|owner| {
            NodeFeed::keyed_on_bus::<Media, _, PlayerBusOwner>(
                &self.session_bus,
                owner.clone(),
                |bus, owner| OnBus { bus, inputs: owner },
                |owner, delivery| {
                    MediaPlayersMessage::Instance(owner.bus, PlayerMessage::Sampled(delivery))
                },
            )
            .subscription()
        });
        let instance_feeds = self.players.iter().map(|(bus, player)| {
            player
                .subscription(config)
                .with(bus.clone())
                .map(|(bus, message)| MediaPlayersMessage::Instance(bus, message))
        });
        Subscription::batch(
            [NodeFeed::on_bus::<PlayerBusOwners, _>(
                &self.session_bus,
                |bus, ()| bus,
                MediaPlayersMessage::Discovered,
            )
            .subscription()]
            .into_iter()
            .chain(player_samples)
            .chain(instance_feeds),
        )
    }
}
