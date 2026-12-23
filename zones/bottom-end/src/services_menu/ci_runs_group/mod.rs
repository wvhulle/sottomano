use std::sync::Arc;

use corredo::engagement::Engagement;
use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, CardedNode};
use sottomano_surfaces::hover_cards::hover_card_body::shown_hover_card::HoverCard;
use sottomano_system_readings::{
    Source,
    ci_runner_tasks::{
        forgejo_runner_tasks::ForgejoRunnerTasksSource,
        woodpecker_agent_tasks::WoodpeckerAgentTasksSource,
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};
mod ci_runner_watches;
mod ci_task;
pub mod discovered_systemd_services;
mod runner_failure;

use std::{borrow::Cow, collections::BTreeMap, mem::take};

pub use ci_runner_watches::{CiRunnerSnapshot, CiRunnerWatches};
pub use ci_task::CiRunnerKind;
use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage, PanelItem,
    PanelNode, PinState, Presence, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::ci_runner_tasks::{
    RunnerAccess, forgejo_runner_tasks::ForgejoRunnerTasks,
    woodpecker_agent_tasks::WoodpeckerAgentTasks,
};
use sottomano_toml_config::Config;

use self::{
    ci_task::{CiTaskFromParent, CiTaskMessage, CiTaskRow, WatchedCiRunner, task_indicator_name},
    discovered_systemd_services::{DiscoveredSystemdServices, ScopedServiceCommands},
    runner_failure::{CiRunnerFailureRow, CiRunnerFromParent},
};
use crate::services_menu::row_shown;

pub struct CiRunsGroup {
    pub services: DiscoveredSystemdServices,
    pub woodpecker_watches: CiRunnerWatches<WoodpeckerAgentTasksSource>,
    pub forgejo_watches: CiRunnerWatches<ForgejoRunnerTasksSource>,
    pub task_rows: BTreeMap<String, CiTaskRow>,
    pub failure_rows: BTreeMap<String, CiRunnerFailureRow>,
    pub restored: RestoredStates,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum CiRunsMessage {
    Services(ScopedServiceCommands),
    WoodpeckerRunner(
        String,
        Result<Arc<WoodpeckerAgentTasks>, <WoodpeckerAgentTasksSource as Source>::SourceError>,
    ),
    ForgejoRunner(
        String,
        Result<Arc<ForgejoRunnerTasks>, <ForgejoRunnerTasksSource as Source>::SourceError>,
    ),
    Task(String, CiTaskMessage),
    RunnerFailure(String, NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CiRunsMessage {
    fn from(message: NodeStateMessage) -> Self {
        CiRunsMessage::State(message)
    }
}

impl Default for CiRunsGroup {
    fn default() -> Self {
        Self {
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
            services: DiscoveredSystemdServices::default(),
            woodpecker_watches: CiRunnerWatches::default(),
            forgejo_watches: CiRunnerWatches::default(),
            task_rows: BTreeMap::new(),
            failure_rows: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
            state: GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::CiRuns)),
        }
    }
}

impl CiRunsGroup {
    fn watched_runners(&self) -> impl Iterator<Item = WatchedCiRunner<'_>> {
        self.woodpecker_watches
            .delivered_runners()
            .chain(self.forgejo_watches.delivered_runners())
    }

    fn reconcile_rows(&mut self) {
        let mut previous_tasks = take(&mut self.task_rows);
        let mut previous_failures = take(&mut self.failure_rows);
        let fresh_state = |title: &str| {
            let mut state = IndicatorState::from(
                self.state
                    .row_key(&NodeName::Named(Cow::Owned(title.to_owned()))),
            );
            self.restored.prepare(&mut state);
            state
        };
        let mut task_rows = BTreeMap::new();
        let mut failure_rows = BTreeMap::new();
        self.watched_runners().for_each(|watched| {
            watched.runner.tasks.iter().for_each(|task| {
                let task_row = previous_tasks.remove(&task.run_label).unwrap_or_else(|| {
                    let title = task_indicator_name(task);
                    CiTaskRow {
                        kind: watched.kind,
                        state: fresh_state(&title),
                        title,
                        run_label: task.run_label.clone(),
                    }
                });
                task_rows.insert(task.run_label.clone(), task_row);
            });
            if matches!(watched.runner.access, RunnerAccess::Complete) {
                return;
            }
            let runner_label = watched.runner_label.to_owned();
            let failure_row =
                previous_failures
                    .remove(&runner_label)
                    .unwrap_or_else(|| CiRunnerFailureRow {
                        kind: watched.kind,
                        runner_label: runner_label.clone(),
                        state: fresh_state(&runner_label),
                    });
            failure_rows.insert(runner_label, failure_row);
        });
        self.task_rows = task_rows;
        self.failure_rows = failure_rows;
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, CiRunsMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        placed: impl Fn(&IndicatorState, Element<'node, CiRunsMessage>) -> Placed,
    ) -> Vec<Placed> {
        let placed = &placed;
        self.watched_runners()
            .flat_map(|watched| {
                let failure = self
                    .failure_rows
                    .get(watched.runner_label)
                    .filter(|failure_row| {
                        row_shown(
                            place,
                            Presence::Listed,
                            failure_row.state.effective_pin(&self.state),
                        )
                    })
                    .map(|failure_row| {
                        let runner_label = watched.runner_label.to_owned();
                        placed(
                            &failure_row.state,
                            failure_row
                                .view(
                                    config,
                                    clock,
                                    place,
                                    CiRunnerFromParent { watched },
                                    &self.state,
                                )
                                .map(move |message| {
                                    CiRunsMessage::RunnerFailure(runner_label.clone(), message)
                                }),
                        )
                    });
                let tasks = watched.runner.tasks.iter().filter_map(move |task| {
                    let task_row = self.task_rows.get(&task.run_label).filter(|task_row| {
                        row_shown(
                            place,
                            Presence::Listed,
                            task_row.state.effective_pin(&self.state),
                        )
                    })?;
                    let run_label = task.run_label.clone();
                    Some(placed(
                        &task_row.state,
                        task_row
                            .view(
                                config,
                                clock,
                                place,
                                CiTaskFromParent { watched, task },
                                &self.state,
                            )
                            .map(move |message| CiRunsMessage::Task(run_label.clone(), message)),
                    ))
                });
                failure.into_iter().chain(tasks)
            })
            .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CiRunsMessage> {
        let task_actions = self.task_rows.iter_mut().map(|(run_label, task_row)| {
            let run_label = run_label.clone();
            task_row
                .update(
                    CiTaskMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(move |message| CiRunsMessage::Task(run_label.clone(), message))
        });
        let failure_actions = self
            .failure_rows
            .iter_mut()
            .map(|(runner_label, failure_row)| {
                let runner_label = runner_label.clone();
                failure_row
                    .update(message.clone(), config, clock, &self.state)
                    .map(move |message| CiRunsMessage::RunnerFailure(runner_label.clone(), message))
            });
        NodeAction::Batch(task_actions.chain(failure_actions).collect())
    }
}

impl PanelNode for CiRunsGroup {
    type Message = CiRunsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CiRunsMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, CiRunsMessage> {
            IconGlyph::from(Phosphor::FlowArrow(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(Row::new())
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            (),
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![icon_view(config)].align_y(Alignment::Center).into(),
        }
    }

    fn update(
        &mut self,
        message: CiRunsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CiRunsMessage> {
        match message {
            CiRunsMessage::Services(scoped_commands) => {
                self.services.receive_pushed(scoped_commands);
                self.woodpecker_watches.adopt_discovered(&self.services);
                self.forgejo_watches.adopt_discovered(&self.services);
                self.reconcile_rows();
                NodeAction::None
            }
            CiRunsMessage::WoodpeckerRunner(runner_label, delivery) => {
                self.woodpecker_watches
                    .receive(runner_label, delivery, clock);
                self.reconcile_rows();
                NodeAction::None
            }
            CiRunsMessage::ForgejoRunner(runner_label, delivery) => {
                self.forgejo_watches.receive(runner_label, delivery, clock);
                self.reconcile_rows();
                NodeAction::None
            }
            CiRunsMessage::Task(run_label, message) => {
                let Some(task_row) = self.task_rows.get_mut(&run_label) else {
                    return NodeAction::None;
                };
                task_row
                    .update(message, config, clock, &self.state)
                    .map(move |message| CiRunsMessage::Task(run_label.clone(), message))
            }
            CiRunsMessage::RunnerFailure(runner_label, message) => {
                let Some(failure_row) = self.failure_rows.get_mut(&runner_label) else {
                    return NodeAction::None;
                };
                failure_row
                    .update(message, config, clock, &self.state)
                    .map(move |message| CiRunsMessage::RunnerFailure(runner_label.clone(), message))
            }
            CiRunsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);

                self.restored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            CiRunsMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);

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
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<CiRunsMessage> {
        let rows_live = self
            .task_rows
            .values()
            .map(|task_row| task_row.state.liveness(&self.state))
            .chain(
                self.failure_rows
                    .values()
                    .map(|failure_row| failure_row.state.liveness(&self.state)),
            )
            .chain([self.state.liveness()])
            .any(|liveness| liveness != Liveness::Closed);
        if !rows_live {
            return Subscription::none();
        }
        Subscription::batch([
            DiscoveredSystemdServices::subscription(&self.session_bus, &self.system_bus)
                .map(CiRunsMessage::Services),
            self.woodpecker_watches
                .subscription(CiRunsMessage::WoodpeckerRunner),
            self.forgejo_watches
                .subscription(CiRunsMessage::ForgejoRunner),
        ])
    }
}

impl CiRunsGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        let total_runs: usize = self
            .watched_runners()
            .map(|watched| watched.runner.tasks.len())
            .sum();
        NodeName::Named(Cow::Owned(match total_runs {
            1 => "1 CI run".to_owned(),
            _ => format!("{total_runs} CI runs"),
        }))
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let failure_card = self.watched_runners().find_map(|watched| {
            let failure_row = self
                .failure_rows
                .get(watched.runner_label)
                .filter(|failure_row| failure_row.name() == *row)?;
            Some(failure_row.hover_card(config, clock, CiRunnerFromParent { watched }, &self.state))
        });
        let task_card = || {
            self.watched_runners()
                .flat_map(|watched| {
                    watched
                        .runner
                        .tasks
                        .iter()
                        .map(move |task| CiTaskFromParent { watched, task })
                })
                .find_map(|from_parent| {
                    let task = from_parent.task;
                    let task_row = self
                        .task_rows
                        .get(&task.run_label)
                        .filter(|task_row| task_row.name() == *row)?;
                    Some(task_row.hover_card(config, clock, from_parent, &self.state))
                })
        };
        failure_card.or_else(task_card)
    }
}
