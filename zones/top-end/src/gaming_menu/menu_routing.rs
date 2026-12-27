use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::{IndicatorGroupFamily, NodeName},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    steam_client_files::steam_library_usage::{SteamLibraryUsage, SteamLibraryUsageSource},
};
use sottomano_toml_config::Config;

use super::{
    GamingMenu,
    gamepad_group::GamepadMessage,
    steam_collections_group::{
        SteamCollectionsMessage, hand_picked_collection::CollectionFromParent,
    },
    steam_downloads_group::SteamDownloadsMessage,
    steam_games_group::SteamGamesMessage,
};

#[derive(Clone, Copy)]
pub struct GamingMenuFromParent<'parent> {
    pub icon_catalog: &'parent IconCatalog,
}

#[derive(Debug, Clone)]
pub enum GamingMenuMessage {
    Gamepad(GamepadMessage),
    SteamDownloads(SteamDownloadsMessage),
    SteamGames(SteamGamesMessage),
    SteamCollections(SteamCollectionsMessage),
    LibraryUsage(Result<SteamLibraryUsage, <SteamLibraryUsageSource as Source>::SourceError>),
    Shared(NodeStateMessage),
}

impl GamingMenu {
    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        icon_catalog: &IconCatalog,
        config: &Config,
        clock: Clock,
    ) -> Option<HoverCard> {
        match key.group.family {
            IndicatorGroupFamily::Gamepad => self.gamepad_group.card(key, config, clock),
            IndicatorGroupFamily::SteamDownloads => {
                self.steam_downloads_group
                    .card(config, clock, &NodeName::Named(key.name.clone()))
            }
            IndicatorGroupFamily::SteamGame | IndicatorGroupFamily::SteamTools => self
                .steam_games_group
                .card(key, &self.library_usage, config, clock),
            IndicatorGroupFamily::SteamCollection
            | IndicatorGroupFamily::SteamFilteredCollections => self.steam_collections_group.card(
                key,
                CollectionFromParent {
                    library: &self.library_usage,
                    icon_catalog,
                },
                config,
                clock,
            ),
            _ => None,
        }
    }
}

impl PanelNode for GamingMenu {
    type Message = GamingMenuMessage;
    type FromParent<'parent> = GamingMenuFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, GamingMenuMessage> {
        let place = match placement {
            DrawPlacement::IndicatorRow(layout) => DrawPlacement::GroupRow(layout),
            other_place => other_place,
        };
        let downloads = match self.steam_downloads_group.presence() {
            Presence::Listed => vec![
                self.steam_downloads_group
                    .view(config, clock, place, (), ())
                    .map(GamingMenuMessage::SteamDownloads),
            ],
            Presence::Unlisted => Vec::new(),
        };
        let groups: Vec<Element<'node, GamingMenuMessage>> = [self
            .gamepad_group
            .view(config, clock, place, (), ())
            .map(GamingMenuMessage::Gamepad)]
        .into_iter()
        .chain(downloads)
        .chain([
            self.steam_games_group
                .view(
                    config,
                    clock,
                    place,
                    from_parent.icon_catalog,
                    &self.library_usage,
                )
                .map(GamingMenuMessage::SteamGames),
            self.steam_collections_group
                .view(
                    config,
                    clock,
                    place,
                    CollectionFromParent {
                        library: &self.library_usage,
                        icon_catalog: from_parent.icon_catalog,
                    },
                    &self.library_usage,
                )
                .map(GamingMenuMessage::SteamCollections),
        ])
        .collect();
        match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(groups).align_y(Alignment::Center).into()
            }
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(groups).into()
            }
        }
    }

    fn update(
        &mut self,
        message: GamingMenuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<GamingMenuMessage> {
        match message {
            GamingMenuMessage::Gamepad(message) => self
                .gamepad_group
                .update(message, config, clock, ())
                .map(GamingMenuMessage::Gamepad),
            GamingMenuMessage::SteamDownloads(message) => self
                .steam_downloads_group
                .update(message, config, clock, ())
                .map(GamingMenuMessage::SteamDownloads),
            GamingMenuMessage::SteamGames(message) => self
                .steam_games_group
                .update(message, config, clock, &self.library_usage)
                .map(GamingMenuMessage::SteamGames),
            GamingMenuMessage::SteamCollections(message) => self
                .steam_collections_group
                .update(message, config, clock, &self.library_usage)
                .map(GamingMenuMessage::SteamCollections),
            GamingMenuMessage::LibraryUsage(delivery) => {
                self.library_usage.receive(delivery, clock);
                NodeAction::Batch(vec![
                    self.steam_games_group
                        .reconciled_games(&self.library_usage, config, clock)
                        .map(GamingMenuMessage::SteamGames),
                    self.steam_collections_group
                        .reconciled_collections(&self.library_usage, config, clock)
                        .map(GamingMenuMessage::SteamCollections),
                ])
            }
            GamingMenuMessage::Shared(shared) => NodeAction::Batch(vec![
                self.gamepad_group
                    .update(GamepadMessage::Shared(shared.clone()), config, clock, ())
                    .map(GamingMenuMessage::Gamepad),
                self.steam_downloads_group
                    .update(
                        SteamDownloadsMessage::State(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(GamingMenuMessage::SteamDownloads),
                self.steam_games_group
                    .update(
                        SteamGamesMessage::Shared(shared.clone()),
                        config,
                        clock,
                        &self.library_usage,
                    )
                    .map(GamingMenuMessage::SteamGames),
                self.steam_collections_group
                    .update(
                        SteamCollectionsMessage::Shared(shared),
                        config,
                        clock,
                        &self.library_usage,
                    )
                    .map(GamingMenuMessage::SteamCollections),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<GamingMenuMessage> {
        Subscription::batch([
            self.gamepad_group
                .subscription(config, ())
                .map(GamingMenuMessage::Gamepad),
            self.steam_downloads_group
                .subscription(config, ())
                .map(GamingMenuMessage::SteamDownloads),
            self.steam_games_group
                .subscription(config, &self.library_usage)
                .map(GamingMenuMessage::SteamGames),
            self.steam_collections_group
                .subscription(config, &self.library_usage)
                .map(GamingMenuMessage::SteamCollections),
            source_subscription(SteamLibraryUsageSource).map(GamingMenuMessage::LibraryUsage),
        ])
    }
}

impl GamingMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        from_parent: GamingMenuFromParent<'node>,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, GamingMenuMessage>> {
        let downloads = match self.steam_downloads_group.presence() {
            Presence::Listed => vec![
                CascadeGroup::with_rows_when_open(
                    self.steam_downloads_group.state.key.clone(),
                    self.steam_downloads_group.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        (),
                        (),
                    ),
                    open_submenus,
                    || self.steam_downloads_group.rows_view(config, clock, layout),
                )
                .map(GamingMenuMessage::SteamDownloads),
            ],
            Presence::Unlisted => Vec::new(),
        };
        self.gamepad_group
            .cascade_groups(config, clock, layout, open_submenus)
            .into_iter()
            .map(|group| group.map(GamingMenuMessage::Gamepad))
            .chain(downloads)
            .chain(
                self.steam_games_group
                    .cascade_groups(
                        config,
                        clock,
                        from_parent.icon_catalog,
                        layout,
                        &self.library_usage,
                        open_submenus,
                    )
                    .into_iter()
                    .map(|group| group.map(GamingMenuMessage::SteamGames)),
            )
            .chain(
                self.steam_collections_group
                    .cascade_groups(
                        config,
                        clock,
                        CollectionFromParent {
                            library: &self.library_usage,
                            icon_catalog: from_parent.icon_catalog,
                        },
                        layout,
                        open_submenus,
                    )
                    .into_iter()
                    .map(|group| group.map(GamingMenuMessage::SteamCollections)),
            )
            .collect()
    }
}
