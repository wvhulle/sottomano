use std::collections::BTreeMap;

use gamepad_steer_xbox::Xbox;
use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, GroupNode, KeyedChildEvent, ListedGroup, MenuNode, NodeAction,
        NodeStateMessage, change_groups, panel_node::PanelNode, renew_groups,
    },
    group_menus::group_menu_view::MenuHandleLook,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{SourceDelivery, source_subscription},
        clock::Clock,
    },
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::GamingGroupKey,
};
use sottomano_system_readings::steam_client_files::{
    running_steam_games::RunningSteamGamesSource,
    steam_collections::{SteamCollectionId, SteamCollectionsSource},
    steam_content_activity::SteamContentActivitySource,
    steam_library_usage::SteamLibraryUsageSource,
    steam_log_lines::SteamAppId,
};
use sottomano_toml_config::Config;

use super::{
    GamingInput, GamingMenu, IconLookup, MenuHandleBadge, MenuHandleIcon, Phosphor,
    SteamDownloadActivity, Weight, download_activity,
    gamepad_group::{ControllerMessage, DiscoveryMessage, GroupReconciling, SteerPropertyReading},
    steam_collections_group::{
        filtered_collections::FilteredCollectionsMessage,
        hand_picked_collection::HandPickedCollectionMessage,
    },
    steam_downloads_group::SteamDownloadsMessage,
    steam_game_icon_request,
    steam_games_group::{SteamGameMessage, SteamToolsMessage},
};
use crate::{
    TopEndParentState, TopEndZone,
    gaming_menu::{
        gamepad_group::controller_group::ControllerGroup,
        steam_collections_group::hand_picked_collection::HandPickedCollection,
        steam_games_group::library_groups::SteamGame,
    },
};

#[derive(Debug, Clone)]
pub enum GamingMenuMessage {
    SteerProperty(SteerPropertyReading),
    ContentActivity(SourceDelivery<SteamContentActivitySource>),
    RunningGames(SourceDelivery<RunningSteamGamesSource>),
    LibraryUsage(SourceDelivery<SteamLibraryUsageSource>),
    Collections(SourceDelivery<SteamCollectionsSource>),
    Controller(String, ControllerMessage),
    ControllerDiscovery(DiscoveryMessage),
    SteamDownloads(SteamDownloadsMessage),
    SteamGame(SteamAppId, SteamGameMessage),
    SteamTools(SteamToolsMessage),
    SteamCollection(SteamCollectionId, HandPickedCollectionMessage),
    FilteredCollections(FilteredCollectionsMessage),
    Shared(NodeStateMessage),
}

impl GamingMenu {
    fn renewed(
        &mut self,
        in_family: impl Fn(&GamingGroupKey) -> bool,
        fresh_keys: &[GamingGroupKey],
        icon_catalog: &IconCatalog,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamingMenuMessage> {
        renew_groups(
            &mut self.groups,
            in_family,
            fresh_keys,
            &self.stored,
            GamingInput {
                readings: &self.readings,
                icon_catalog,
            },
            config,
            clock,
        )
    }

    fn group_update(
        &mut self,
        key: GamingGroupKey,
        message: GamingMenuMessage,
        icon_catalog: &IconCatalog,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamingMenuMessage> {
        let input = GamingInput {
            readings: &self.readings,
            icon_catalog,
        };
        match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message, input, config, clock),
            None => NodeAction::None,
        }
    }

    fn library_changed(
        &mut self,
        icon_catalog: &IconCatalog,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamingMenuMessage> {
        let fresh_keys = [self.settle_running_games(), self.settle_collections()].concat();
        self.renewed(
            |key| {
                matches!(
                    key,
                    GamingGroupKey::SteamGame(_)
                        | GamingGroupKey::SteamTools
                        | GamingGroupKey::SteamCollection(_)
                )
            },
            &fresh_keys,
            icon_catalog,
            config,
            clock,
        )
    }
}

const STEAM_CLIENT_APP: SteamAppId = SteamAppId { number: 7 };

impl MenuNode for GamingMenu {
    type Zone = TopEndZone;

    fn discovered_groups() -> Vec<ListedGroup> {
        vec![
            ListedGroup::unfed::<ControllerGroup>(
                IndicatorGroupFamily::Gamepad,
                &ControllerGroup::listed_indicators(Xbox),
            )
            .with_discovered(ControllerGroup::discovered_indicators()),
            ListedGroup::unfed::<SteamGame>(
                IndicatorGroupFamily::SteamGame,
                &SteamGame::listed_indicators(STEAM_CLIENT_APP),
            )
            .with_discovered(SteamGame::discovered_indicators()),
            ListedGroup::unfed::<HandPickedCollection>(
                IndicatorGroupFamily::SteamCollection,
                &BTreeMap::new(),
            )
            .with_discovered(HandPickedCollection::discovered_indicators()),
        ]
    }

    fn handle_look(&self, parent_state: TopEndParentState<'_>) -> MenuHandleLook {
        let icon_catalog = parent_state.icon_catalog;

        let running_game = self
            .readings
            .running_games
            .get()
            .and_then(|running| running.games.first());
        let icon = match running_game {
            Some(running_game) => {
                match icon_catalog.drawable_icon(&steam_game_icon_request(running_game.app_id)) {
                    IconLookup::Drawable(drawable_icon) => {
                        MenuHandleIcon::Image(drawable_icon.handle.clone())
                    }
                    IconLookup::Pending | IconLookup::Missing => MenuHandleIcon::TopicGlyph,
                }
            }
            None => MenuHandleIcon::TopicGlyph,
        };
        let badge = match download_activity(&self.readings.content_activity) {
            SteamDownloadActivity::Downloading => {
                MenuHandleBadge::Badged(Phosphor::ArrowDown(Weight::Bold))
            }
            SteamDownloadActivity::Quiet => MenuHandleBadge::Unbadged,
        };
        MenuHandleLook { icon, badge }
    }

    fn child_input<'node>(
        &'node self,
        parent_state: TopEndParentState<'node>,
        _config: &'node Config,
    ) -> Self::ChildInput<'node> {
        GamingInput {
            readings: &self.readings,
            icon_catalog: parent_state.icon_catalog,
        }
    }

    fn update(
        &mut self,
        message: GamingMenuMessage,
        parent_state: TopEndParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamingMenuMessage> {
        let icon_catalog = parent_state.icon_catalog;

        let key = match &message {
            GamingMenuMessage::Controller(
                custody_key,
                ControllerMessage::Indicator(KeyedChildEvent {
                    event: ChildEvent::Node(press),
                    ..
                }),
            ) => return self.controller_pressed(custody_key.clone(), *press),
            GamingMenuMessage::Controller(custody_key, _) => {
                GamingGroupKey::Controller(custody_key.clone())
            }
            GamingMenuMessage::ControllerDiscovery(_) => GamingGroupKey::ControllerDiscovery,
            GamingMenuMessage::SteamDownloads(_) => GamingGroupKey::SteamDownloads,
            GamingMenuMessage::SteamGame(app_id, _) => GamingGroupKey::SteamGame(*app_id),
            GamingMenuMessage::SteamTools(_) => GamingGroupKey::SteamTools,
            GamingMenuMessage::SteamCollection(collection_id, _) => {
                GamingGroupKey::SteamCollection(collection_id.clone())
            }
            GamingMenuMessage::FilteredCollections(_) => GamingGroupKey::FilteredCollections,
            GamingMenuMessage::SteerProperty(_)
            | GamingMenuMessage::ContentActivity(_)
            | GamingMenuMessage::RunningGames(_)
            | GamingMenuMessage::LibraryUsage(_)
            | GamingMenuMessage::Collections(_)
            | GamingMenuMessage::Shared(_) => {
                return self.reading_delivered(message, icon_catalog, config, clock);
            }
        };
        self.group_update(key, message, icon_catalog, config, clock)
    }

    fn subscription<'node>(
        &'node self,
        parent_state: TopEndParentState<'node>,
        config: &'node Config,
    ) -> Subscription<GamingMenuMessage> {
        let icon_catalog = parent_state.icon_catalog;

        let input = GamingInput {
            readings: &self.readings,
            icon_catalog,
        };
        Subscription::batch([
            self.gamepad_steer_feeds(),
            source_subscription(SteamContentActivitySource).map(GamingMenuMessage::ContentActivity),
            source_subscription(RunningSteamGamesSource).map(GamingMenuMessage::RunningGames),
            source_subscription(SteamCollectionsSource).map(GamingMenuMessage::Collections),
            source_subscription(SteamLibraryUsageSource).map(GamingMenuMessage::LibraryUsage),
            self.group_subscriptions(input, config),
        ])
    }
}

impl GamingMenu {
    fn reading_delivered(
        &mut self,
        message: GamingMenuMessage,
        icon_catalog: &IconCatalog,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamingMenuMessage> {
        match message {
            GamingMenuMessage::SteerProperty(reading) => {
                match self.readings.gamepad_state.receive_property(reading, clock) {
                    GroupReconciling::Needed => {
                        let fresh_keys = self.settle_controllers();
                        self.renewed(
                            |key| matches!(key, GamingGroupKey::Controller(_)),
                            &fresh_keys,
                            icon_catalog,
                            config,
                            clock,
                        )
                    }
                    GroupReconciling::Unneeded => NodeAction::None,
                }
            }
            GamingMenuMessage::ContentActivity(delivery) => {
                self.readings.content_activity.receive(delivery, clock);
                self.renewed(
                    |key| *key == GamingGroupKey::SteamDownloads,
                    &[],
                    icon_catalog,
                    config,
                    clock,
                )
            }
            GamingMenuMessage::RunningGames(delivery) => {
                self.readings.running_games.receive(delivery, clock);
                let fresh_keys = self.settle_running_games();
                self.renewed(
                    |key| matches!(key, GamingGroupKey::SteamGame(_)),
                    &fresh_keys,
                    icon_catalog,
                    config,
                    clock,
                )
            }
            GamingMenuMessage::LibraryUsage(delivery) => {
                self.readings.library_usage.receive(delivery, clock);
                self.library_changed(icon_catalog, config, clock)
            }
            GamingMenuMessage::Collections(delivery) => {
                self.readings.collections.receive(delivery, clock);
                let fresh_keys = self.settle_collections();
                self.renewed(
                    |key| {
                        matches!(
                            key,
                            GamingGroupKey::SteamCollection(_)
                                | GamingGroupKey::FilteredCollections
                        )
                    },
                    &fresh_keys,
                    icon_catalog,
                    config,
                    clock,
                )
            }
            GamingMenuMessage::Shared(shared) => {
                self.session_bus.adopt(&shared);
                self.system_bus.adopt(&shared);
                self.stored.update(&shared);
                let input = GamingInput {
                    readings: &self.readings,
                    icon_catalog,
                };
                change_groups(&mut self.groups, |key, group| {
                    group.state_changed(key, shared.clone(), input, config, clock)
                })
            }
            GamingMenuMessage::Controller(..)
            | GamingMenuMessage::ControllerDiscovery(_)
            | GamingMenuMessage::SteamDownloads(_)
            | GamingMenuMessage::SteamGame(..)
            | GamingMenuMessage::SteamTools(_)
            | GamingMenuMessage::SteamCollection(..)
            | GamingMenuMessage::FilteredCollections(_) => {
                unreachable!("group messages go to their group")
            }
        }
    }
}
