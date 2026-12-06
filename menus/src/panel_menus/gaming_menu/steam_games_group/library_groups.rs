use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{DynIndicator, ErasedIndicator, IndicatorGroup, PanelNode},
    },
    panel_menus::gaming_menu::{
        ErasedNode, IconCatalog, SteamGamesGroup,
        steam_games_group::{
            GameActivity, SteamGamesInteraction, SteamGamesMessage, SteamLibraryUsage,
            game_processes::GameProcesses,
            install_size::InstallSize,
            protondb_rating::ProtonDbRating,
            running_game::RunningGame,
            sorted_tools, steam_game_icon,
            steam_pages::SteamPageLink,
            steam_tools::{SteamTool, ToolsSummary},
        },
    },
};
#[derive(Clone, Copy)]
pub struct SteamGame<'model> {
    pub steam_games: &'model SteamGamesGroup,
    pub activity: GameActivity<'model>,
    pub icon_catalog: &'model IconCatalog,
}

impl<'model> PanelNode<'model> for SteamGame<'model> {
    type Message = SteamGamesMessage;
    type Interaction = SteamGamesInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::Named(
            self.activity
                .installed_game()
                .installed_app
                .name
                .clone()
                .into(),
        )
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        steam_game_icon(
            self.icon_catalog,
            self.activity.installed_game().installed_app.app_id,
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let app_id = self.activity.installed_game().installed_app.app_id;
        let shared: [ErasedNode<'model>; 3] = [
            ErasedIndicator(ProtonDbRating {
                app_id,
                compatibility_summaries: &self.steam_games.compatibility_summaries,
            })
            .into(),
            ErasedIndicator(SteamPageLink::controller_config(app_id)).into(),
            ErasedIndicator(SteamPageLink::store_page(app_id)).into(),
        ];
        let activity_rows: Vec<ErasedNode<'model>> = match self.activity {
            GameActivity::Running {
                installed_game,
                running_game,
            } => vec![
                ErasedIndicator(RunningGame { running_game }).into(),
                ErasedIndicator(GameProcesses { running_game }).into(),
                ErasedIndicator(InstallSize { installed_game }).into(),
            ],
            GameActivity::Installed(installed_game) => vec![
                ErasedIndicator(InstallSize { installed_game }).into(),
                ErasedIndicator(SteamPageLink::launch(app_id)).into(),
            ],
        };
        activity_rows.into_iter().chain(shared).collect()
    }
}

impl<'model> IndicatorGroup<'model> for SteamGame<'model> {
    type Headline = Box<dyn DynIndicator<'model> + 'model>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::SteamGame,
            self.activity
                .installed_game()
                .installed_app
                .app_id
                .number
                .to_string(),
        )
    }

    fn headline(&self) -> Box<dyn DynIndicator<'model> + 'model> {
        match self.activity {
            GameActivity::Running { running_game, .. } => {
                ErasedIndicator(RunningGame { running_game }).into()
            }
            GameActivity::Installed(installed_game) => {
                ErasedIndicator(InstallSize { installed_game }).into()
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct SteamTools<'model> {
    pub library_usage: &'model SteamLibraryUsage,
}

impl<'model> PanelNode<'model> for SteamTools<'model> {
    type Message = SteamGamesMessage;
    type Interaction = SteamGamesInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::SteamTools.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Wrench(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        sorted_tools(self.library_usage)
            .into_iter()
            .map(|entry| {
                ErasedIndicator(SteamTool {
                    installed_app: entry.installed_app,
                    folder_usage: entry.folder_usage,
                })
                .into()
            })
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for SteamTools<'model> {
    type Headline = ErasedIndicator<ToolsSummary>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::SteamTools)
    }

    fn headline(&self) -> ErasedIndicator<ToolsSummary> {
        let tools = sorted_tools(self.library_usage);
        ErasedIndicator(ToolsSummary {
            tools_bytes: tools
                .iter()
                .map(|entry| entry.installed_app.size_on_disk_bytes)
                .sum(),
            tool_count: tools.len(),
        })
    }
}
