use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, ChildEvent, DrawPlacement, KeyedChildEvent, NodeAction,
    NodeStateMessage, PanelNode, change_groups, panel_node::PanelNode as IndexedNode, renew_groups,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{SourceDelivery, source_subscription},
        clock::Clock,
    },
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    icon_catalog::drawable_icon_catalog::IconCatalog,
    menu_handles::{menu_group_keys::GamingGroupKey, node_key::NodeKey},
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
    GamingInput, GamingMenu,
    gamepad_group::{ControllerMessage, DiscoveryMessage, GroupReconciling, SteerPropertyReading},
    steam_collections_group::{
        filtered_collections::FilteredCollectionsMessage,
        hand_picked_collection::HandPickedCollectionMessage,
    },
    steam_downloads_group::SteamDownloadsMessage,
    steam_games_group::{SteamGameMessage, SteamToolsMessage},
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
    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        icon_catalog: &'node IconCatalog,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, GamingMenuMessage>> {
        let input = GamingInput {
            readings: &self.readings,
            icon_catalog,
        };
        self.group_cascades(input, config, clock, layout, open_submenus)
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        icon_catalog: &IconCatalog,
        config: &Config,
        clock: Clock,
    ) -> Option<HoverCard> {
        let input = GamingInput {
            readings: &self.readings,
            icon_catalog,
        };
        match self.group_card(key, input, config, clock) {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }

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

impl PanelNode for GamingMenu {
    type Message = GamingMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent IconCatalog;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): (),
        icon_catalog: &'node IconCatalog,
    ) -> Element<'node, GamingMenuMessage> {
        let input = GamingInput {
            readings: &self.readings,
            icon_catalog,
        };
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    input,
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(self.group_views(input, config, clock, placement))
                    .align_y(Alignment::Center)
                    .into()
            }
        }
    }

    fn update(
        &mut self,
        message: GamingMenuMessage,
        config: &Config,
        clock: Clock,
        icon_catalog: &IconCatalog,
    ) -> NodeAction<GamingMenuMessage> {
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

    fn subscription(
        &self,
        config: &Config,
        icon_catalog: &IconCatalog,
    ) -> Subscription<GamingMenuMessage> {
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
