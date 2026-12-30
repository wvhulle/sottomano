use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, ListedIndicator, Liveness, NodeAction, NodeGestures,
    NodeStateMessage, group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_keys::ci_run_indicators::{CiRunKey, CiRunSubject},
    menu_handles::menu_group_keys::ServicesGroupKey,
};
use sottomano_system_commands::sink_write_errors::GuestPowerError;
use sottomano_system_readings::{
    Source,
    ci_runner_tasks::{
        forgejo_runner_tasks::{ForgejoRunnerTasks, ForgejoRunnerTasksSource},
        woodpecker_agent_tasks::{WoodpeckerAgentTasks, WoodpeckerAgentTasksSource},
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};
use sottomano_toml_config::Config;

use self::{
    ci_runner_watches::CiRunnerReadings,
    ci_task::{CiTaskIndicator, task_indicator_name},
    runner_failure::CiRunnerFailure,
};
use crate::services_menu::{
    ServicesMenu,
    discovered_systemd_services::{DiscoveredSystemdServices, ScopedServiceCommands},
    menu_routing::ServicesMenuMessage,
};

mod ci_runner_watches;
mod ci_task;
mod runner_failure;

pub use ci_runner_watches::{CiRunnerSnapshot, CiRunnerWatches};

#[derive(Debug, Clone)]
pub enum CiRunMessage {
    CancelRun,
    CancelFinished(Result<(), GuestPowerError>),
}

#[derive(Debug, Clone)]
pub enum CiRunsMessage {
    Services(ScopedServiceCommands),
    WoodpeckerRunner(
        String,
        Result<WoodpeckerAgentTasks, <WoodpeckerAgentTasksSource as Source>::SourceError>,
    ),
    ForgejoRunner(
        String,
        Result<ForgejoRunnerTasks, <ForgejoRunnerTasksSource as Source>::SourceError>,
    ),
    Indicator(KeyedChildEvent<CiRunKey, CiRunMessage>),
    State(NodeStateMessage),
}

pub struct CiRunsGroup {
    pub services: DiscoveredSystemdServices,
    pub readings: CiRunnerReadings,
    pub indicators: BTreeMap<CiRunKey, Box<dyn IndicatorNode<CiRunsGroup>>>,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

impl Default for CiRunsGroup {
    fn default() -> Self {
        Self {
            services: DiscoveredSystemdServices::default(),
            readings: CiRunnerReadings::default(),
            indicators: BTreeMap::new(),
            state: GroupState::default(),
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
        }
    }
}

impl From<KeyedChildEvent<CiRunKey, CiRunMessage>> for CiRunsMessage {
    fn from(event: KeyedChildEvent<CiRunKey, CiRunMessage>) -> Self {
        CiRunsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for CiRunsMessage {
    fn from(message: NodeStateMessage) -> Self {
        CiRunsMessage::State(message)
    }
}

impl Index<CiRunKey> for CiRunsGroup {
    type Output = dyn IndicatorNode<CiRunsGroup>;

    fn index(&self, key: CiRunKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for CiRunsGroup {
    type ChildKey = CiRunKey;
    type Child = dyn IndicatorNode<CiRunsGroup>;
    type ChildMessage = CiRunMessage;
    type ChildInput<'parent> = &'parent CiRunnerReadings;
    type Message = CiRunsMessage;

    fn child_keys(&self) -> impl Iterator<Item = CiRunKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for CiRunsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let total_runs: usize = self
            .readings
            .watched_runners()
            .map(|watched| watched.runner.tasks.len())
            .sum();
        match total_runs {
            1 => formatter.write_str("1 CI run"),
            _ => write!(formatter, "{total_runs} CI runs"),
        }
    }
}

impl CiRunsGroup {
    fn reconcile_indicators(&mut self, group_key: ServicesGroupKey) {
        let mut reported_keys = BTreeSet::new();
        self.readings.watched_runners().for_each(|watched| {
            let runner_key = |subject| CiRunKey {
                runner_kind: watched.kind,
                runner_label: watched.runner_label.to_owned(),
                subject,
            };
            if let Some(failure) = CiRunnerFailure::reported(&watched) {
                let key = runner_key(CiRunSubject::RunnerFailure);
                reported_keys.insert(key.clone());
                Self::renew_indicator(
                    &mut self.indicators,
                    (key, Box::new(failure)),
                    &group_key,
                    &self.state,
                );
            }
            watched.runner.tasks.iter().for_each(|task| {
                let key = runner_key(CiRunSubject::Task {
                    title: task_indicator_name(task),
                });
                reported_keys.insert(key.clone());
                Self::renew_indicator(
                    &mut self.indicators,
                    (key, Box::new(CiTaskIndicator::running(&watched, task))),
                    &group_key,
                    &self.state,
                );
            });
        });
        self.indicators
            .retain(|key, _entry| reported_keys.contains(key));
    }
}

impl GroupNode for CiRunsGroup {
    type Parent = ServicesMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                Phosphor::GitBranch(Weight::Regular).into(),
                "Each run",
                CiTaskIndicator::listed_sections(),
            )
            .pressed(&CiTaskIndicator::listed_presses()),
            ListedIndicator::discovered(
                Phosphor::GitBranch(Weight::Regular).into(),
                "Each unreadable runner",
                CiRunnerFailure::listed_sections(),
            ),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> &CiRunnerReadings {
        &self.readings
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::FlowArrow(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &ServicesGroupKey,
        message: CiRunsMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CiRunsMessage> {
        match message {
            CiRunsMessage::Services(scoped_commands) => {
                self.services.receive(scoped_commands, clock);
                self.readings
                    .woodpecker_watches
                    .adopt_discovered(&self.services);
                self.readings
                    .forgejo_watches
                    .adopt_discovered(&self.services);
                self.reconcile_indicators(*group_key);
                NodeAction::None
            }
            CiRunsMessage::WoodpeckerRunner(runner_label, delivery) => {
                self.readings
                    .woodpecker_watches
                    .receive(runner_label, delivery, clock);
                self.reconcile_indicators(*group_key);
                NodeAction::None
            }
            CiRunsMessage::ForgejoRunner(runner_label, delivery) => {
                self.readings
                    .forgejo_watches
                    .receive(runner_label, delivery, clock);
                self.reconcile_indicators(*group_key);
                NodeAction::None
            }
            CiRunsMessage::Indicator(KeyedChildEvent { key, event }) => Self::update_indicator(
                &mut self.indicators,
                KeyedChildEvent { key, event },
                &self.readings,
                group_key,
                &self.state,
                config,
                clock,
            ),
            CiRunsMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<CiRunsMessage> {
        let indicators_liveness = self.liveness_among(self.child_keys(), &self.state);
        match self.state.liveness() {
            Liveness::Closed if indicators_liveness == Liveness::Closed => Subscription::none(),
            Liveness::Closed | Liveness::Open | Liveness::Shown => Subscription::batch([
                DiscoveredSystemdServices::subscription(&self.session_bus, &self.system_bus)
                    .map(CiRunsMessage::Services),
                self.readings
                    .woodpecker_watches
                    .subscription(CiRunsMessage::WoodpeckerRunner),
                self.readings
                    .forgejo_watches
                    .subscription(CiRunsMessage::ForgejoRunner),
            ]),
        }
    }
}

impl From<KeyedGroupMessage<ServicesGroupKey, CiRunsMessage>> for ServicesMenuMessage {
    fn from(keyed: KeyedGroupMessage<ServicesGroupKey, CiRunsMessage>) -> Self {
        ServicesMenuMessage::CiRuns(keyed.message)
    }
}

impl TryFrom<ServicesMenuMessage> for CiRunsMessage {
    type Error = ServicesMenuMessage;

    fn try_from(message: ServicesMenuMessage) -> Result<Self, ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::CiRuns(message) => Ok(message),
            other => Err(other),
        }
    }
}
