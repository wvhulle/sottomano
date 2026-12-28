use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    MenuGroup, NodeAction, NodeStateMessage, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{SourceDelivery, source_subscription},
        clock::Clock,
    },
    menu_handles::menu_group_keys::{MediaGroupKey, PlayerKey},
};
use sottomano_system_readings::{
    Source,
    media_playback_audio::mpris_players::{
        MediaSource, PlayerBusOwners, PlayerBusOwnersSource, mpris_player_name,
    },
};
use sottomano_toml_config::Config;

pub use self::player_group::{PlayerGroup, PlayerIndicatorMessage, PlayerInput, PlayerMessage};
use super::{MediaInput, MediaMenu, menu_routing::MediaMenuMessage};
use crate::TopEndParentState;

mod lyrics;
mod player_commands;
pub(crate) mod player_group;
mod player_node;
mod player_readings;
mod player_updates;
mod seek_position;
mod session_buttons;
mod track;
mod transport;

impl MediaMenu {
    pub(super) fn player_owners_delivered(
        &mut self,
        delivery: Result<PlayerBusOwners, <PlayerBusOwnersSource as Source>::SourceError>,
        clock: Clock,
    ) {
        self.player_owners.receive(delivery, clock);
        let listed_buses: Vec<String> = self
            .player_owners
            .get()
            .into_iter()
            .flat_map(|player_owners| &player_owners.listed_players)
            .map(|owner| owner.bus.clone())
            .collect();
        self.player_media
            .retain(|bus, _media| listed_buses.contains(bus));
        self.groups.retain(|key, _group| match key {
            MediaGroupKey::Player(player) => listed_buses.contains(&player.bus),
            MediaGroupKey::Audio | MediaGroupKey::Capture | MediaGroupKey::VoiceDictation => true,
        });
    }

    pub(super) fn player_sampled(
        &mut self,
        bus: String,
        delivery: SourceDelivery<MediaSource>,
        parent_state: TopEndParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MediaMenuMessage> {
        let listed = self
            .player_owners
            .get()
            .into_iter()
            .flat_map(|player_owners| &player_owners.listed_players)
            .any(|owner| owner.bus == bus);
        if !listed {
            return NodeAction::None;
        }
        let listed_key = self
            .groups
            .keys()
            .find(|key| matches!(key, MediaGroupKey::Player(player) if player.bus == bus))
            .cloned();
        let newly_listed = listed_key.is_none();
        let key = listed_key.unwrap_or_else(|| {
            MediaGroupKey::Player(PlayerKey {
                bus: bus.clone(),
                player_name: match &delivery {
                    Ok(media) => media.identity.clone(),
                    Err(_) => mpris_player_name(&bus).to_owned(),
                },
            })
        });
        if newly_listed {
            let player: Box<dyn MenuGroup<MediaMenu>> = Box::new(PlayerGroup::new(
                bus.clone(),
                self.session_bus.clone(),
                self.system_bus.clone(),
            ));
            self.groups.insert(key.clone(), player);
        }
        self.player_media
            .entry(bus)
            .or_default()
            .receive(delivery, clock);
        let input = MediaInput {
            audio_session: parent_state.audio_session,
            camera_holders: parent_state.camera_holders,
            player_media: &self.player_media,
            desktop_entries: parent_state.desktop_entries,
        };
        let Some(player) = self.groups.get_mut(&key) else {
            return NodeAction::None;
        };
        let restored = match &self.stored {
            RestoredStates::Restored(stored) if newly_listed => player.state_changed(
                key.clone(),
                NodeStateMessage::Restore(stored.clone()),
                input,
                config,
                clock,
            ),
            RestoredStates::Restored(_) | RestoredStates::Unrestored => NodeAction::None,
        };
        let followed = player.menu_reading_changed(key, input, config, clock);
        NodeAction::Batch(vec![restored, followed])
    }

    pub(super) fn player_feeds(&self) -> Subscription<MediaMenuMessage> {
        let player_samples = self
            .player_owners
            .get()
            .into_iter()
            .flat_map(|player_owners| &player_owners.listed_players)
            .map(|owner| {
                self.session_bus
                    .subscription(|bus| {
                        source_subscription(MediaSource {
                            session_bus: bus,
                            player: owner.clone(),
                        })
                        .with(owner.clone())
                    })
                    .map(|(owner, delivery)| {
                        MediaMenuMessage::PlayerSampled(owner.bus, Box::new(delivery))
                    })
            });
        Subscription::batch(
            [self
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(PlayerBusOwnersSource { session_bus })
                })
                .map(MediaMenuMessage::PlayerOwners)]
            .into_iter()
            .chain(player_samples),
        )
    }
}
