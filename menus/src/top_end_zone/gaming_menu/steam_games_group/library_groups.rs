use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space, row},
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_commands::steam_client_pages::{SteamClientPage, open_steam_client_page};
use sottomano_system_readings::steam_client_files::steam_log_lines::SteamAppId;
use sottomano_toml_config::Config;

use super::{
    GameActivity, GameRowFromParent,
    game_processes::{GAME_PROCESSES_NAME, GameProcessesRow},
    install_size::{INSTALL_SIZE_NAME, InstallSizeRow},
    protondb_rating::{PROTONDB_NAME, ProtonDbMessage, ProtonDbRow},
    running_game::{RUNNING_GAME_NAME, RunningGameRow},
    steam_game_icon_request,
    steam_pages::{PageLinkMessage, SteamPageLink, SteamPageLinkRow},
};
use crate::{
    bottom_end_zone::session_menu::RowSelection,
    group_indicators::{
        node_tree::{
            DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
            PanelNode, PinState,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
};

#[derive(Clone, Copy)]
pub struct SteamGameFromParent<'parent> {
    pub activity: GameActivity<'parent>,
    pub icon_catalog: &'parent IconCatalog,
}

pub struct SteamGame {
    pub app_id: SteamAppId,
    pub name: NodeName,
    pub running_game: RunningGameRow,
    pub processes: GameProcessesRow,
    pub install_size: InstallSizeRow,
    pub launch: SteamPageLinkRow,
    pub protondb: ProtonDbRow,
    pub controller_config: SteamPageLinkRow,
    pub store_page: SteamPageLinkRow,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum SteamGameMessage {
    RunningGame(NodeStateMessage),
    Processes(NodeStateMessage),
    InstallSize(NodeStateMessage),
    Launch(PageLinkMessage),
    ProtonDb(ProtonDbMessage),
    ControllerConfig(PageLinkMessage),
    StorePage(PageLinkMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SteamGameMessage {
    fn from(message: NodeStateMessage) -> Self {
        SteamGameMessage::State(message)
    }
}

fn opened_page(page: SteamClientPage) -> NodeAction<SteamGameMessage> {
    logged_failure_task(
        format!("open Steam page {page:?}"),
        open_steam_client_page(page),
    )
    .into()
}

impl SteamGame {
    #[must_use]
    pub fn new(app_id: SteamAppId, name: NodeName) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::SteamGame,
            app_id.number.to_string(),
        ));
        let row_state = |row_name| IndicatorState::from(state.row_key(NodeName::fixed(row_name)));
        let link_row = |link: SteamPageLink| SteamPageLinkRow {
            state: row_state(link.name),
            link,
        };
        Self {
            app_id,
            name,
            running_game: RunningGameRow {
                state: row_state(RUNNING_GAME_NAME),
            },
            processes: GameProcessesRow {
                state: row_state(GAME_PROCESSES_NAME),
            },
            install_size: InstallSizeRow {
                state: row_state(INSTALL_SIZE_NAME),
            },
            launch: link_row(SteamPageLink::launch(app_id)),
            protondb: ProtonDbRow {
                app_id,
                compatibility: SubscribedSnapshot::default(),
                state: row_state(PROTONDB_NAME),
            },
            controller_config: link_row(SteamPageLink::controller_config(app_id)),
            store_page: link_row(SteamPageLink::store_page(app_id)),
            state,
        }
    }

    #[must_use]
    pub fn icon_view<'node>(
        &self,
        config: &Config,
        icon_catalog: &IconCatalog,
    ) -> Element<'node, SteamGameMessage> {
        match icon_catalog.drawable_icon(&steam_game_icon_request(self.app_id)) {
            Some(drawable_icon) => drawable_icon.handle.view(
                config.theme.font.icon_size_px,
                StatusLook::default().activity.image_opacity(),
            ),
            None => Space::new().into(),
        }
    }

    fn headline_view<'node>(
        &self,
        config: &Config,
        activity: GameActivity<'_>,
    ) -> Element<'node, SteamGameMessage> {
        match activity {
            GameActivity::Running { .. } => {
                RunningGameRow::value_view(config, activity).map(SteamGameMessage::RunningGame)
            }
            GameActivity::Installed(_) => {
                InstallSizeRow::value_view(config, activity).map(SteamGameMessage::InstallSize)
            }
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        activity: GameActivity<'node>,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SteamGameMessage>> {
        self.placed_rows(
            config,
            clock,
            GameRowFromParent { activity },
            DrawPlacement::MenuRow(layout),
            RowSelection::Listed,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        row_input: GameRowFromParent<'node>,
        place: DrawPlacement,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, SteamGameMessage>) -> Placed,
    ) -> Vec<Placed> {
        let running = match row_input.activity {
            GameActivity::Running { .. } => [
                selection
                    .admits(self.running_game.state.effective_pin(&self.state))
                    .then(|| {
                        placed(
                            &self.running_game.state,
                            self.running_game
                                .view(config, clock, place, row_input, &self.state)
                                .map(SteamGameMessage::RunningGame),
                        )
                    }),
                selection
                    .admits(self.processes.state.effective_pin(&self.state))
                    .then(|| {
                        placed(
                            &self.processes.state,
                            self.processes
                                .view(config, clock, place, row_input, &self.state)
                                .map(SteamGameMessage::Processes),
                        )
                    }),
            ]
            .into_iter()
            .flatten()
            .collect(),
            GameActivity::Installed(_) => Vec::new(),
        };
        let install_size = selection
            .admits(self.install_size.state.effective_pin(&self.state))
            .then(|| {
                placed(
                    &self.install_size.state,
                    self.install_size
                        .view(config, clock, place, row_input, &self.state)
                        .map(SteamGameMessage::InstallSize),
                )
            });
        let launch = match row_input.activity {
            GameActivity::Installed(_)
                if selection.admits(self.launch.state.effective_pin(&self.state)) =>
            {
                vec![placed(
                    &self.launch.state,
                    self.launch
                        .view(config, clock, place, (), &self.state)
                        .map(SteamGameMessage::Launch),
                )]
            }
            GameActivity::Installed(_) | GameActivity::Running { .. } => Vec::new(),
        };
        let links = [
            selection
                .admits(self.protondb.state.effective_pin(&self.state))
                .then(|| {
                    placed(
                        &self.protondb.state,
                        self.protondb
                            .view(config, clock, place, (), &self.state)
                            .map(SteamGameMessage::ProtonDb),
                    )
                }),
            selection
                .admits(self.controller_config.state.effective_pin(&self.state))
                .then(|| {
                    placed(
                        &self.controller_config.state,
                        self.controller_config
                            .view(config, clock, place, (), &self.state)
                            .map(SteamGameMessage::ControllerConfig),
                    )
                }),
            selection
                .admits(self.store_page.state.effective_pin(&self.state))
                .then(|| {
                    placed(
                        &self.store_page.state,
                        self.store_page
                            .view(config, clock, place, (), &self.state)
                            .map(SteamGameMessage::StorePage),
                    )
                }),
        ];
        running
            .into_iter()
            .chain(install_size)
            .chain(launch)
            .chain(links.into_iter().flatten())
            .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SteamGameMessage> {
        NodeAction::Batch(vec![
            self.running_game
                .update(message.clone(), config, clock, &self.state)
                .map(SteamGameMessage::RunningGame),
            self.processes
                .update(message.clone(), config, clock, &self.state)
                .map(SteamGameMessage::Processes),
            self.install_size
                .update(message.clone(), config, clock, &self.state)
                .map(SteamGameMessage::InstallSize),
            self.launch
                .update(
                    PageLinkMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SteamGameMessage::Launch),
            self.protondb
                .update(
                    ProtonDbMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SteamGameMessage::ProtonDb),
            self.controller_config
                .update(
                    PageLinkMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SteamGameMessage::ControllerConfig),
            self.store_page
                .update(
                    PageLinkMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(SteamGameMessage::StorePage),
        ])
    }
}

impl PanelNode for SteamGame {
    type Message = SteamGameMessage;
    type FromParent<'parent> = SteamGameFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SteamGameMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| self.icon_view(config, from_parent.icon_catalog))
                    .value(self.headline_view(config, from_parent.activity))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(self.icon_view(config, from_parent.icon_catalog))
                        .value(self.headline_view(config, from_parent.activity))
                        .group_view(&self.state, config)
                });
                Row::with_children(headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    GameRowFromParent {
                        activity: from_parent.activity,
                    },
                    DrawPlacement::PanelItem,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => row![
                self.icon_view(config, from_parent.icon_catalog),
                self.headline_view(config, from_parent.activity)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: SteamGameMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SteamGameMessage> {
        match message {
            SteamGameMessage::Launch(PageLinkMessage::Open) => opened_page(self.launch.link.page),
            SteamGameMessage::ControllerConfig(PageLinkMessage::Open) => {
                opened_page(self.controller_config.link.page)
            }
            SteamGameMessage::StorePage(PageLinkMessage::Open) => {
                opened_page(self.store_page.link.page)
            }
            SteamGameMessage::RunningGame(message) => self
                .running_game
                .update(message, config, clock, &self.state)
                .map(SteamGameMessage::RunningGame),
            SteamGameMessage::Processes(message) => self
                .processes
                .update(message, config, clock, &self.state)
                .map(SteamGameMessage::Processes),
            SteamGameMessage::InstallSize(message) => self
                .install_size
                .update(message, config, clock, &self.state)
                .map(SteamGameMessage::InstallSize),
            SteamGameMessage::Launch(message) => self
                .launch
                .update(message, config, clock, &self.state)
                .map(SteamGameMessage::Launch),
            SteamGameMessage::ProtonDb(message) => self
                .protondb
                .update(message, config, clock, &self.state)
                .map(SteamGameMessage::ProtonDb),
            SteamGameMessage::ControllerConfig(message) => self
                .controller_config
                .update(message, config, clock, &self.state)
                .map(SteamGameMessage::ControllerConfig),
            SteamGameMessage::StorePage(message) => self
                .store_page
                .update(message, config, clock, &self.state)
                .map(SteamGameMessage::StorePage),
            SteamGameMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            SteamGameMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<SteamGameMessage> {
        self.protondb
            .subscription(config, &self.state)
            .map(SteamGameMessage::ProtonDb)
    }
}
