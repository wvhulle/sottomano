use std::{
    collections::BTreeSet,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::ci_run_indicators::{CiRunKey, CiRunSubject},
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
use crate::services_menu::discovered_systemd_services::{
    DiscoveredSystemdServices, ScopedServiceCommands,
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
    pub indicators: ChildNodes<CiRunsGroup>,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

impl Default for CiRunsGroup {
    fn default() -> Self {
        Self {
            services: DiscoveredSystemdServices::default(),
            readings: CiRunnerReadings::default(),
            indicators: ChildNodes::default(),
            state: GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::CiRuns)),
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
        &self.indicators[key]
    }
}

impl PanelNode for CiRunsGroup {
    type ChildKey = CiRunKey;
    type Child = dyn IndicatorNode<CiRunsGroup>;
    type ChildMessage = CiRunMessage;
    type ChildInput<'parent> = &'parent CiRunnerReadings;
    type Message = CiRunsMessage;

    fn child_keys(&self) -> impl Iterator<Item = CiRunKey> {
        self.indicators.entries.keys().cloned()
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
    fn reconcile_indicators(&mut self) {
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
                self.indicators.renew_quiet(&self.state, key, failure);
            }
            watched.runner.tasks.iter().for_each(|task| {
                let key = runner_key(CiRunSubject::Task {
                    title: task_indicator_name(task),
                });
                reported_keys.insert(key.clone());
                self.indicators.renew_quiet(
                    &self.state,
                    key,
                    CiTaskIndicator::running(&watched, task),
                );
            });
        });
        self.indicators
            .entries
            .retain(|key, _entry| reported_keys.contains(key));
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, CiRunsMessage>> {
        self.indicators
            .menu_rows(&self.readings, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, CiRunsMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::FlowArrow(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            &self.readings,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators
            .named_card(row, &self.readings, config, clock)
    }

    pub fn update(
        &mut self,
        message: CiRunsMessage,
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
                self.reconcile_indicators();
                NodeAction::None
            }
            CiRunsMessage::WoodpeckerRunner(runner_label, delivery) => {
                self.readings
                    .woodpecker_watches
                    .receive(runner_label, delivery, clock);
                self.reconcile_indicators();
                NodeAction::None
            }
            CiRunsMessage::ForgejoRunner(runner_label, delivery) => {
                self.readings
                    .forgejo_watches
                    .receive(runner_label, delivery, clock);
                self.reconcile_indicators();
                NodeAction::None
            }
            CiRunsMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicators
                    .update(key, event, &self.readings, &self.state, config, clock)
            }
            CiRunsMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<CiRunsMessage> {
        let indicators_liveness = self
            .indicators
            .liveness_among(self.child_keys(), &self.state);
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
