use std::collections::BTreeMap;

use gamepad_steer_xbox::Xbox;
use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, GroupNode, KeyedChildEvent, ListedGroup, MenuNode, NodeAction,
        NodeStateMessage, panel_node::PanelNode, renew_groups, share_state_change,
    },
    group_menus::group_menu_view::MenuHandleLook,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{SourceDelivery, source_subscription},
        clock::Clock,
    },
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
    gamepad_group::{ControllerMessage, DiscoveryMessage, SteerPropertyReading},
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
        input: GamingInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamingMenuMessage> {
        renew_groups(
            &mut self.groups,
            in_family,
            fresh_keys,
            &self.stored,
            input,
            config,
            clock,
        )
    }

    fn group_update(
        &mut self,
        key: GamingGroupKey,
        message: GamingMenuMessage,
        input: GamingInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamingMenuMessage> {
        match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message, input, config, clock),
            None => NodeAction::None,
        }
    }

    fn library_changed(
        &mut self,
        input: GamingInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamingMenuMessage> {
        let fresh_keys = [
            self.settle_running_games(input.readings),
            self.settle_collections(input.readings),
        ]
        .concat();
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
            input,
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
            ListedGroup::discovered::<ControllerGroup>(
                IndicatorGroupFamily::Gamepad,
                ControllerGroup::discovered_glyph(),
                &ControllerGroup::listed_indicators(Xbox),
            )
            .with_discovered(ControllerGroup::discovered_indicators()),
            ListedGroup::discovered::<SteamGame>(
                IndicatorGroupFamily::SteamGame,
                SteamGame::discovered_glyph(),
                &SteamGame::listed_indicators(STEAM_CLIENT_APP),
            )
            .with_discovered(SteamGame::discovered_indicators()),
            ListedGroup::discovered::<HandPickedCollection>(
                IndicatorGroupFamily::SteamCollection,
                HandPickedCollection::discovered_glyph(),
                &BTreeMap::new(),
            )
            .with_discovered(HandPickedCollection::discovered_indicators()),
        ]
    }

    fn handle_look(&self, parent_state: TopEndParentState<'_>) -> MenuHandleLook {
        let icon_catalog = parent_state.icon_catalog;

        let running_game = parent_state
            .gaming_readings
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
        let badge = match download_activity(&parent_state.gaming_readings.content_activity) {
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
        GamingInput::from(parent_state)
    }

    fn update(
        &mut self,
        message: GamingMenuMessage,
        parent_state: TopEndParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamingMenuMessage> {
        let input = GamingInput::from(parent_state);

        let key = match &message {
            GamingMenuMessage::Controller(
                custody_key,
                ControllerMessage::Indicator(KeyedChildEvent {
                    event: ChildEvent::Node(press),
                    ..
                }),
            ) => return self.controller_pressed(custody_key.clone(), *press, input.readings),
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
                return self.reading_delivered(message, input, config, clock);
            }
        };
        self.group_update(key, message, input, config, clock)
    }

    fn subscription<'node>(
        &'node self,
        parent_state: TopEndParentState<'node>,
        config: &'node Config,
    ) -> Subscription<GamingMenuMessage> {
        let input = GamingInput::from(parent_state);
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
        input: GamingInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<GamingMenuMessage> {
        match message {
            GamingMenuMessage::SteerProperty(
                SteerPropertyReading::Controllers(_) | SteerPropertyReading::Bindings(_),
            ) => {
                let fresh_keys = self.settle_controllers(input.readings);
                self.renewed(
                    |key| matches!(key, GamingGroupKey::Controller(_)),
                    &fresh_keys,
                    input,
                    config,
                    clock,
                )
            }
            GamingMenuMessage::SteerProperty(_) => NodeAction::None,
            GamingMenuMessage::ContentActivity(_) => self.renewed(
                |key| *key == GamingGroupKey::SteamDownloads,
                &[],
                input,
                config,
                clock,
            ),
            GamingMenuMessage::RunningGames(_) => {
                let fresh_keys = self.settle_running_games(input.readings);
                self.renewed(
                    |key| matches!(key, GamingGroupKey::SteamGame(_)),
                    &fresh_keys,
                    input,
                    config,
                    clock,
                )
            }
            GamingMenuMessage::LibraryUsage(_) => self.library_changed(input, config, clock),
            GamingMenuMessage::Collections(_) => {
                let fresh_keys = self.settle_collections(input.readings);
                self.renewed(
                    |key| {
                        matches!(
                            key,
                            GamingGroupKey::SteamCollection(_)
                                | GamingGroupKey::FilteredCollections
                        )
                    },
                    &fresh_keys,
                    input,
                    config,
                    clock,
                )
            }
            GamingMenuMessage::Shared(shared) => {
                self.session_bus.adopt(&shared);
                self.system_bus.adopt(&shared);
                self.stored.update(&shared);
                share_state_change(&mut self.groups, &shared, input, config, clock)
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

impl<'parent> From<TopEndParentState<'parent>> for GamingInput<'parent> {
    fn from(parent_state: TopEndParentState<'parent>) -> Self {
        Self {
            readings: parent_state.gaming_readings,
            icon_catalog: parent_state.icon_catalog,
        }
    }
}
