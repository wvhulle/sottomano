use sottomano_surfaces::glyph_icons::phosphor::{Phosphor, Weight};

use self::steam_tool_row::SteamToolRow;
mod game_row;
use iced::Element;
use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;
use sottomano_toml_config::Config;

use self::game_row::GameRow;
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod game_processes_indicator;
mod install_size_indicator;
mod protondb_rating_indicator;
mod running_game_indicator;
mod steam_page_indicators;
mod steam_tool_row;

use std::{cmp::Reverse, collections::BTreeMap};

use chrono::Locale;
use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, snapshot_subscription},
        clock::Clock,
    },
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_commands::steam_client_pages::{SteamClientPage, open_steam_client_page};
use sottomano_system_readings::{
    SnapshotDelivery,
    steam_client_files::{
        protondb_compatibility_summary::ProtonDbCompatibility,
        running_steam_games::{RunningSteamGame, RunningSteamGames},
        steam_app_kinds::SteamLibraryRole,
        steam_app_manifests::InstalledSteamApp,
        steam_library_usage::{SteamLibraryFolderUsage, SteamLibraryUsage},
        steam_log_lines::SteamAppId,
    },
    theme_icons::icon_requests::{IconRequest, window_theme_icon_request},
};
use uom::si::{f64::Ratio, ratio::ratio};

use self::{
    game_processes_indicator::game_processes_indicator,
    install_size_indicator::install_size_indicator,
    protondb_rating_indicator::protondb_rating_indicator,
    running_game_indicator::running_game_indicator,
    steam_page_indicators::{controller_config_indicator, launch_indicator, store_page_indicator},
    steam_tool_row::{sorted_tools, steam_tool_indicator, tools_summary_indicator},
};
use crate::group_indicators::{
    group_indicator::GroupIndicator, indicator_drawing::IndicatorIcon,
    subscribed_snapshot::SubscribedSnapshot,
};

fn steam_game_icon_request(app_id: SteamAppId) -> IconRequest {
    window_theme_icon_request(&format!("steam_icon_{}", app_id.number))
}

fn steam_game_icon(icon_catalog: &IconCatalog, app_id: SteamAppId) -> IndicatorIcon {
    icon_catalog
        .drawable_icon(&steam_game_icon_request(app_id))
        .map_or(IndicatorIcon::Absent, |drawable_icon| {
            IndicatorIcon::Image(drawable_icon.handle.clone())
        })
}

#[derive(Debug)]
pub enum SteamGamesMessage {
    RunningGames(SnapshotDelivery<RunningSteamGames>),
    LibraryUsage(SnapshotDelivery<SteamLibraryUsage>),
    CompatibilityFetched(SteamAppId, SnapshotDelivery<ProtonDbCompatibility>),
}

#[derive(Debug, Clone, Copy)]
pub enum SteamGamesInteraction {
    OpenPage(SteamClientPage),
}

struct LibraryEntry<'library> {
    installed_app: &'library InstalledSteamApp,
    folder_usage: &'library SteamLibraryFolderUsage,
}

#[derive(Clone, Copy)]
pub struct InstalledGame<'library> {
    installed_app: &'library InstalledSteamApp,
    folder_usage: &'library SteamLibraryFolderUsage,
    library_share: Ratio,
}

#[derive(Clone, Copy)]
pub enum GameActivity<'library> {
    Installed(InstalledGame<'library>),
    Running {
        installed_game: InstalledGame<'library>,
        running_game: &'library RunningSteamGame,
    },
}

impl GameActivity<'_> {
    const fn installed_game(&self) -> &InstalledGame<'_> {
        match self {
            GameActivity::Installed(installed_game)
            | GameActivity::Running { installed_game, .. } => installed_game,
        }
    }
}

fn library_entries(library_usage: &SteamLibraryUsage) -> impl Iterator<Item = LibraryEntry<'_>> {
    library_usage
        .folders
        .iter()
        .flat_map(|folder_usage| {
            folder_usage
                .library_folder
                .installed_apps
                .iter()
                .map(move |installed_app| LibraryEntry {
                    installed_app,
                    folder_usage,
                })
        })
        .filter(|entry| entry.installed_app.size_on_disk_bytes > 0)
}

fn entries_in_role(
    library_usage: &SteamLibraryUsage,
    role: SteamLibraryRole,
) -> impl Iterator<Item = LibraryEntry<'_>> {
    library_entries(library_usage).filter(move |entry| {
        library_usage
            .app_kinds
            .installed_app_kind(entry.installed_app.app_id)
            .library_role()
            == role
    })
}

fn library_share(installed_app: &InstalledSteamApp, library_bytes: u64) -> Ratio {
    let game_bytes = installed_app.size_on_disk_bytes as f64;
    let total_bytes = library_bytes.max(1) as f64;
    Ratio::new::<ratio>((game_bytes / total_bytes).clamp(0.0, 1.0))
}

#[derive(Default)]
pub struct SteamGamesGroup {
    running_games: SubscribedSnapshot<RunningSteamGames>,
    library_usage: SubscribedSnapshot<SteamLibraryUsage>,
    compatibility_summaries: BTreeMap<SteamAppId, SubscribedSnapshot<ProtonDbCompatibility>>,
}

impl SteamGamesGroup {
    pub fn subscription() -> Subscription<SteamGamesMessage> {
        Subscription::batch([
            snapshot_subscription::<RunningSteamGames>(()).map(SteamGamesMessage::RunningGames),
            snapshot_subscription::<SteamLibraryUsage>(()).map(SteamGamesMessage::LibraryUsage),
        ])
    }

    pub fn update(&mut self, message: SteamGamesMessage, clock: Clock) -> Task<SteamGamesMessage> {
        match message {
            SteamGamesMessage::RunningGames(delivery) => {
                self.running_games.receive(delivery, clock);
            }
            SteamGamesMessage::LibraryUsage(delivery) => {
                self.library_usage.receive(delivery, clock);
            }
            SteamGamesMessage::CompatibilityFetched(app_id, delivery) => {
                self.compatibility_summaries
                    .entry(app_id)
                    .or_default()
                    .receive(delivery, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: SteamGamesInteraction) -> Task<SteamGamesMessage> {
        match interaction {
            SteamGamesInteraction::OpenPage(page) => logged_failure_task(
                format!("open Steam page {page:?}"),
                open_steam_client_page(page),
            ),
        }
    }

    #[must_use]
    pub fn icon_requests(&self) -> Vec<IconRequest> {
        self.library_usage
            .get()
            .into_iter()
            .flat_map(|library_usage| entries_in_role(library_usage, SteamLibraryRole::Playable))
            .map(|entry| steam_game_icon_request(entry.installed_app.app_id))
            .collect()
    }

    #[must_use]
    pub fn running_game_icon_request(&self) -> Option<IconRequest> {
        let running_game = self.running_games.get()?.games.first()?;
        Some(steam_game_icon_request(running_game.app_id))
    }

    fn game_activities<'library>(
        &'library self,
        library_usage: &'library SteamLibraryUsage,
    ) -> Vec<GameActivity<'library>> {
        let library_bytes: u64 = library_entries(library_usage)
            .map(|entry| entry.installed_app.size_on_disk_bytes)
            .sum();
        let running_games: &[RunningSteamGame] = self
            .running_games
            .get()
            .map_or(&[], |running| running.games.as_slice());
        let mut activities: Vec<GameActivity<'library>> =
            entries_in_role(library_usage, SteamLibraryRole::Playable)
                .map(|entry| {
                    let installed_game = InstalledGame {
                        installed_app: entry.installed_app,
                        folder_usage: entry.folder_usage,
                        library_share: library_share(entry.installed_app, library_bytes),
                    };
                    match running_games
                        .iter()
                        .find(|running_game| running_game.app_id == entry.installed_app.app_id)
                    {
                        Some(running_game) => GameActivity::Running {
                            installed_game,
                            running_game,
                        },
                        None => GameActivity::Installed(installed_game),
                    }
                })
                .collect();
        activities.sort_by_key(|activity| {
            let running_first = match activity {
                GameActivity::Running { .. } => 0,
                GameActivity::Installed(_) => 1,
            };
            (
                running_first,
                Reverse(activity.installed_game().installed_app.size_on_disk_bytes),
            )
        });
        activities
    }

    fn game_rows<'library>(
        &'library self,
        activity: GameActivity<'library>,
        locale: Locale,
    ) -> Vec<GroupIndicator<'library>> {
        let app_id = activity.installed_game().installed_app.app_id;
        let shared_rows = [
            protondb_rating_indicator(app_id, &self.compatibility_summaries),
            controller_config_indicator(app_id),
            store_page_indicator(app_id),
        ];
        match activity {
            GameActivity::Running {
                installed_game,
                running_game,
            } => [
                running_game_indicator(running_game),
                game_processes_indicator(running_game),
                install_size_indicator(&installed_game, locale),
            ]
            .into_iter()
            .chain(shared_rows)
            .collect(),
            GameActivity::Installed(installed_game) => [
                install_size_indicator(&installed_game, locale),
                launch_indicator(app_id),
            ]
            .into_iter()
            .chain(shared_rows)
            .collect(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct SteamGameNode<'model> {
    pub steam_games: &'model SteamGamesGroup,
    pub activity: GameActivity<'model>,
    pub icon_catalog: &'model IconCatalog,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> SteamGameNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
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

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::Named(
            self.activity
                .installed_game()
                .installed_app
                .name
                .clone()
                .into(),
        )
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        let game_icon = steam_game_icon(
            self.icon_catalog,
            self.activity.installed_game().installed_app.app_id,
        );
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            match self.activity {
                GameActivity::Running { running_game, .. } => {
                    running_game_indicator(running_game).with_icon(game_icon)
                }
                GameActivity::Installed(installed_game) => {
                    install_size_indicator(&installed_game, self.config.calendar.locale)
                        .with_icon(game_icon)
                }
            },
        )
    }
}

impl<'model> PanelNode<'model> for SteamGameNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        group
            .steam_games
            .game_rows(group.activity, group.config.calendar.locale)
            .into_iter()
            .map(|indicator| Box::new(GameRow { group, indicator }) as BoxedNode<'model>)
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

#[derive(Clone, Copy)]
pub struct SteamToolsGroupNode<'model> {
    pub library_usage: &'model SteamLibraryUsage,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> SteamToolsGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::SteamTools)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::SteamTools.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        let tools = sorted_tools(self.library_usage);
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::SteamTools,
            tools_summary_indicator(
                tools
                    .iter()
                    .map(|entry| entry.installed_app.size_on_disk_bytes)
                    .sum(),
                tools.len(),
                self.config.calendar.locale,
            )
            .with_headline_glyph(Phosphor::Wrench(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for SteamToolsGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        sorted_tools(group.library_usage)
            .into_iter()
            .map(|entry| {
                steam_tool_indicator(
                    entry.installed_app,
                    entry.folder_usage,
                    group.config.calendar.locale,
                )
            })
            .into_iter()
            .map(|indicator| Box::new(SteamToolRow { group, indicator }) as BoxedNode<'model>)
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

impl SteamGamesGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
        icon_catalog: &'model IconCatalog,
    ) -> Vec<BoxedNode<'model>> {
        let Some(library_usage) = self.library_usage.get() else {
            return Vec::new();
        };
        let tools_group = (!sorted_tools(library_usage).is_empty()).then(|| {
            Box::new(SteamToolsGroupNode {
                library_usage,
                config,
                node_states,
            }) as BoxedNode<'model>
        });
        self.game_activities(library_usage)
            .into_iter()
            .map(|activity| {
                Box::new(SteamGameNode {
                    steam_games: self,
                    activity,
                    icon_catalog,
                    config,
                    node_states,
                }) as BoxedNode<'model>
            })
            .chain(tools_group)
            .collect()
    }
}
