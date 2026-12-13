use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, RestoredStates,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::steam_client_files::{
    running_steam_games::RunningSteamGames, steam_library_usage::SteamLibraryUsage,
    steam_log_lines::SteamAppId,
};
use sottomano_toml_config::Config;

use super::{
    SteamGame, SteamGameFromParent, SteamGameMessage, SteamGamesGroup, SteamGamesMessage,
    SteamToolsMessage, game_activities, steam_tools::sorted_tools,
};

impl SteamGamesGroup {
    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        icon_catalog: &'node IconCatalog,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, SteamGamesMessage>> {
        let Some(library_usage) = self.library_usage.get() else {
            return Vec::new();
        };
        let place = DrawPlacement::MenuHeader(layout);
        let tools = (!sorted_tools(library_usage).is_empty()).then(|| {
            CascadeGroup {
                identity: self.tools.state.identity.clone(),
                header: self
                    .tools
                    .view(config, clock, place, &self.library_usage, ()),
                rows: self
                    .tools
                    .rows_view(config, clock, &self.library_usage, layout),
            }
            .map(SteamGamesMessage::Tools)
        });
        game_activities(&self.running_games, &self.library_usage, library_usage)
            .into_iter()
            .filter_map(|activity| {
                let app_id = activity.installed_game().installed_app.app_id;
                let game = self.games.get(&app_id)?;
                Some(
                    CascadeGroup {
                        identity: game.state.identity.clone(),
                        header: game.view(
                            config,
                            clock,
                            place,
                            SteamGameFromParent {
                                activity,
                                icon_catalog,
                            },
                            (),
                        ),
                        rows: game.rows_view(config, clock, activity, layout),
                    }
                    .map(move |message| SteamGamesMessage::Game(app_id, message)),
                )
            })
            .chain(tools)
            .collect()
    }

    fn reconciled_games(&mut self, config: &Config, clock: Clock) -> NodeAction<SteamGamesMessage> {
        let Some(library_usage) = self.library_usage.get() else {
            return NodeAction::None;
        };
        let activities = game_activities(&self.running_games, &self.library_usage, library_usage);
        let app_ids: Vec<SteamAppId> = activities
            .iter()
            .map(|activity| activity.installed_game().installed_app.app_id)
            .collect();
        let names = NodeName::numbered_namesakes(
            activities
                .iter()
                .map(|activity| activity.installed_game().installed_app.name.clone()),
        );
        self.tools.reconcile_rows(library_usage);
        self.games.retain(|app_id, _| app_ids.contains(app_id));
        let game_actions = app_ids
            .into_iter()
            .zip(names)
            .map(|(app_id, name)| {
                if let Some(game) = self.games.get_mut(&app_id) {
                    game.name = name;
                    NodeAction::None
                } else {
                    let mut game = SteamGame::new(app_id, name);
                    let restored = match &self.stored {
                        RestoredStates::Restored(stored) => game.update(
                            SteamGameMessage::State(NodeStateMessage::Restore(stored.clone())),
                            config,
                            clock,
                            (),
                        ),
                        RestoredStates::Unrestored => NodeAction::None,
                    };
                    self.games.insert(app_id, game);
                    restored.map(move |message| SteamGamesMessage::Game(app_id, message))
                }
            })
            .collect();
        NodeAction::Batch(vec![
            NodeAction::Shell(ShellRequest::RequestIcons),
            NodeAction::Batch(game_actions),
        ])
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        let row = NodeName::Named(key.name.clone());
        let library_usage = self.library_usage.get()?;
        if key.group == self.tools.state.identity {
            return self.tools.card(config, clock, &self.library_usage, &row);
        }
        game_activities(&self.running_games, &self.library_usage, library_usage)
            .into_iter()
            .find_map(|activity| {
                let game = self
                    .games
                    .get(&activity.installed_game().installed_app.app_id)?;
                (game.state.identity == key.group).then(|| game.card(config, activity, &row, clock))
            })
            .unwrap_or_default()
    }
}

impl PanelNode for SteamGamesGroup {
    type Message = SteamGamesMessage;
    type FromParent<'parent> = &'parent IconCatalog;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SteamGamesMessage> {
        let Some(library_usage) = self.library_usage.get() else {
            return Column::new().into();
        };
        let icon_catalog = from_parent;
        let place = placement;
        let tools = (!sorted_tools(library_usage).is_empty()).then(|| {
            self.tools
                .view(config, clock, place, &self.library_usage, ())
                .map(SteamGamesMessage::Tools)
        });
        let game_headers: Vec<Element<'node, SteamGamesMessage>> =
            game_activities(&self.running_games, &self.library_usage, library_usage)
                .into_iter()
                .filter_map(|activity| {
                    let app_id = activity.installed_game().installed_app.app_id;
                    let game = self.games.get(&app_id)?;
                    Some(
                        game.view(
                            config,
                            clock,
                            place,
                            SteamGameFromParent {
                                activity,
                                icon_catalog,
                            },
                            (),
                        )
                        .map(move |message| SteamGamesMessage::Game(app_id, message)),
                    )
                })
                .chain(tools)
                .collect();
        match place {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => Row::with_children(game_headers)
                .align_y(Alignment::Center)
                .into(),
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) => {
                Column::with_children(game_headers).into()
            }
        }
    }

    fn update(
        &mut self,
        message: SteamGamesMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SteamGamesMessage> {
        match message {
            SteamGamesMessage::RunningGames(delivery) => {
                self.running_games.receive_pushed(delivery);
                self.reconciled_games(config, clock)
            }
            SteamGamesMessage::LibraryUsage(delivery) => {
                self.library_usage.receive_pushed(delivery);
                self.reconciled_games(config, clock)
            }
            SteamGamesMessage::Game(app_id, message) => {
                let Some(game) = self.games.get_mut(&app_id) else {
                    return NodeAction::None;
                };
                game.update(message, config, clock, ())
                    .map(move |message| SteamGamesMessage::Game(app_id, message))
            }
            SteamGamesMessage::Tools(message) => self
                .tools
                .update(message, config, clock, ())
                .map(SteamGamesMessage::Tools),
            SteamGamesMessage::Shared(shared) => {
                self.stored.update(&shared);
                let tools_action = self
                    .tools
                    .update(SteamToolsMessage::State(shared.clone()), config, clock, ())
                    .map(SteamGamesMessage::Tools);
                let game_actions = self
                    .games
                    .iter_mut()
                    .map(|(app_id, game)| {
                        let app_id = *app_id;
                        game.update(SteamGameMessage::State(shared.clone()), config, clock, ())
                            .map(move |message| SteamGamesMessage::Game(app_id, message))
                    })
                    .collect();
                NodeAction::Batch(vec![tools_action, NodeAction::Batch(game_actions)])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<SteamGamesMessage> {
        Subscription::batch(
            [
                pushed_subscription::<RunningSteamGames>(()).map(SteamGamesMessage::RunningGames),
                pushed_subscription::<SteamLibraryUsage>(()).map(SteamGamesMessage::LibraryUsage),
            ]
            .into_iter()
            .chain(self.games.iter().map(|(app_id, game)| {
                game.subscription(config, ())
                    .with(*app_id)
                    .map(|(app_id, message)| SteamGamesMessage::Game(app_id, message))
            })),
        )
    }
}
