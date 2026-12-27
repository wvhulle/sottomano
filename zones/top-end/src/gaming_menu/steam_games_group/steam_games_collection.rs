use std::{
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
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::IndicatorKey,
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::{IndicatorGroupFamily, NodeName},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::steam_client_files::{
    running_steam_games::RunningSteamGamesSource, steam_log_lines::SteamAppId,
};
use sottomano_toml_config::Config;

use super::{
    super::steam_library_entries::SteamLibraryReading, RunningGameActivity, SteamGame,
    SteamGameMessage, SteamGamesGroup, SteamGamesMessage, SteamToolsMessage, game_activities,
};

struct ShownGame<'node> {
    activity: RunningGameActivity<'node>,
    game: &'node SteamGame,
}

fn game_action(
    app_id: SteamAppId,
    action: NodeAction<SteamGameMessage>,
) -> NodeAction<SteamGamesMessage> {
    action.map(move |message| SteamGamesMessage::Game(app_id, message))
}

impl Index<SteamAppId> for SteamGamesGroup {
    type Output = SteamGame;

    fn index(&self, app_id: SteamAppId) -> &Self::Output {
        &self.games[&app_id]
    }
}

impl Display for SteamGamesGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SteamGame.title())
    }
}

impl PanelNode for SteamGamesGroup {
    type ChildKey = SteamAppId;
    type Child = SteamGame;
    type ChildMessage = SteamGameMessage;
    type ChildInput<'parent> = RunningGameActivity<'parent>;
    type Message = SteamGamesMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamAppId> {
        self.games.keys().copied()
    }
}

impl SteamGamesGroup {
    fn shown_games<'node>(
        &'node self,
        library: &'node SteamLibraryReading,
    ) -> impl Iterator<Item = ShownGame<'node>> {
        library
            .get()
            .into_iter()
            .flat_map(|library_usage| game_activities(&self.running_games, library, library_usage))
            .filter_map(|activity| {
                let game = self
                    .games
                    .get(&activity.installed_game.installed_app.app_id)?;
                Some(ShownGame { activity, game })
            })
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        icon_catalog: &'node IconCatalog,
        layout: MenuRowLayout,
        library: &'node SteamLibraryReading,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, SteamGamesMessage>> {
        let tools = (self.tools.presence() == Presence::Listed).then(|| {
            CascadeGroup::with_rows_when_open(
                self.tools.state.key.clone(),
                self.tools
                    .view(library, config, clock, DrawPlacement::GroupRow(layout)),
                open_submenus,
                || self.tools.rows_view(library, config, clock, layout),
            )
            .map(SteamGamesMessage::Tools)
        });
        self.shown_games(library)
            .map(|ShownGame { activity, game }| {
                let app_id = game.app_id;
                CascadeGroup::with_rows_when_open(
                    game.state.key.clone(),
                    game.view(
                        activity,
                        icon_catalog,
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                    ),
                    open_submenus,
                    || game.rows_view(activity, config, clock, layout),
                )
                .map(move |message| SteamGamesMessage::Game(app_id, message))
            })
            .chain(tools)
            .collect()
    }

    pub fn reconciled_games(
        &mut self,
        library: &SteamLibraryReading,
    ) -> NodeAction<SteamGamesMessage> {
        let Some(library_usage) = library.get() else {
            return NodeAction::None;
        };
        let activities = game_activities(&self.running_games, library, library_usage);
        let names = NodeName::numbered_namesakes(
            activities
                .iter()
                .map(|activity| activity.installed_game.installed_app.name.clone()),
        );
        self.tools.reconcile_tools(library_usage);
        self.games.retain(|app_id, _game| {
            activities
                .iter()
                .any(|activity| activity.installed_game.installed_app.app_id == *app_id)
        });
        activities
            .iter()
            .zip(names)
            .map(|(activity, name)| {
                let app_id = activity.installed_game.installed_app.app_id;
                if let Some(game) = self.games.get_mut(&app_id) {
                    game.name = name;
                    return NodeAction::None;
                }
                let mut game = SteamGame::new(app_id, name);
                let restored = match &self.stored {
                    RestoredStates::Restored(stored) => {
                        game.state_changed(NodeStateMessage::Restore(stored.clone()))
                    }
                    RestoredStates::Unrestored => NodeAction::None,
                };
                self.games.insert(app_id, game);
                game_action(app_id, restored)
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        library: &SteamLibraryReading,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        let row = NodeName::Named(key.name.clone());
        if key.group == self.tools.state.key {
            return self.tools.card(library, &row, config, clock);
        }
        match self
            .shown_games(library)
            .find(|shown| shown.game.state.key == key.group)
        {
            Some(ShownGame { activity, game }) => game.card(activity, &row, config, clock),
            None => CardOffer::NoCard,
        }
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        library: &'node SteamLibraryReading,
        icon_catalog: &'node IconCatalog,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, SteamGamesMessage> {
        let tools = (self.tools.presence() == Presence::Listed).then(|| {
            self.tools
                .view(library, config, clock, placement)
                .map(SteamGamesMessage::Tools)
        });
        let headers = self
            .shown_games(library)
            .map(|ShownGame { activity, game }| {
                let app_id = game.app_id;
                game.view(activity, icon_catalog, config, clock, placement)
                    .map(move |message| SteamGamesMessage::Game(app_id, message))
            })
            .chain(tools);
        match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => Row::with_children(headers)
                .align_y(Alignment::Center)
                .into(),
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(headers).into()
            }
        }
    }

    pub fn update(
        &mut self,
        message: SteamGamesMessage,
        library: &SteamLibraryReading,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SteamGamesMessage> {
        match message {
            SteamGamesMessage::RunningGames(delivery) => {
                self.running_games.receive(delivery, clock);
                self.reconciled_games(library)
            }
            SteamGamesMessage::Game(app_id, message) => {
                let Some(library_usage) = library.get() else {
                    return NodeAction::None;
                };
                let Some(activity) = game_activities(&self.running_games, library, library_usage)
                    .into_iter()
                    .find(|activity| activity.installed_game.installed_app.app_id == app_id)
                else {
                    return NodeAction::None;
                };
                match self.games.get_mut(&app_id) {
                    Some(game) => {
                        game_action(app_id, game.update(message, activity, config, clock))
                    }
                    None => NodeAction::None,
                }
            }
            SteamGamesMessage::Tools(message) => {
                self.tools.update(message).map(SteamGamesMessage::Tools)
            }
            SteamGamesMessage::Shared(shared) => {
                self.stored.update(&shared);
                let tools = self
                    .tools
                    .update(SteamToolsMessage::State(shared.clone()))
                    .map(SteamGamesMessage::Tools);
                self.games
                    .iter_mut()
                    .map(|(app_id, game)| game_action(*app_id, game.state_changed(shared.clone())))
                    .chain([tools])
                    .collect()
            }
        }
    }

    pub fn subscription(
        &self,
        library: &SteamLibraryReading,
        config: &Config,
    ) -> Subscription<SteamGamesMessage> {
        Subscription::batch(
            self.shown_games(library)
                .map(|ShownGame { activity, game }| {
                    game.subscription(activity, config)
                        .with(game.app_id)
                        .map(|(app_id, message)| SteamGamesMessage::Game(app_id, message))
                })
                .chain([source_subscription(RunningSteamGamesSource)
                    .map(SteamGamesMessage::RunningGames)]),
        )
    }
}
