use std::collections::BTreeMap;

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::subscribed_snapshot::SubscribedSnapshot;
use sottomano_surfaces::background_runtime::{
    background_work::snapshot_subscription, clock::Clock,
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    ci_runner_tasks::{
        CiRunnerTasks,
        forgejo_runner_tasks::{ForgejoRunnerTasks, ForgejoRunnerWatch},
        systemd_service_runner_discovery::DiscoveredCiRunner,
        woodpecker_agent_tasks::{WoodpeckerAgentTasks, WoodpeckerAgentWatch},
    },
    system_protocol_clients::journal_follow::JournalFollowError,
    systemd_units_journal::{SystemdUnitScope, service_commands::ServiceCommand},
};

use super::{
    CiRunnerKind, ci_task::WatchedCiRunner, discovered_systemd_services::DiscoveredSystemdServices,
};

pub trait CiRunnerSnapshot: SnapshotSource<Error = JournalFollowError> {
    const KIND: CiRunnerKind;

    fn runner(&self) -> &CiRunnerTasks;

    fn discovered(
        scope: SystemdUnitScope,
        command: &ServiceCommand,
    ) -> Option<DiscoveredCiRunner<Self::StreamInputs>>;
}

impl CiRunnerSnapshot for WoodpeckerAgentTasks {
    const KIND: CiRunnerKind = CiRunnerKind::Woodpecker;

    fn runner(&self) -> &CiRunnerTasks {
        &self.runner
    }

    fn discovered(
        scope: SystemdUnitScope,
        command: &ServiceCommand,
    ) -> Option<DiscoveredCiRunner<WoodpeckerAgentWatch>> {
        WoodpeckerAgentWatch::discovered(scope, command)
    }
}

impl CiRunnerSnapshot for ForgejoRunnerTasks {
    const KIND: CiRunnerKind = CiRunnerKind::Forgejo;

    fn runner(&self) -> &CiRunnerTasks {
        &self.runner
    }

    fn discovered(
        scope: SystemdUnitScope,
        command: &ServiceCommand,
    ) -> Option<DiscoveredCiRunner<ForgejoRunnerWatch>> {
        ForgejoRunnerWatch::discovered(scope, command)
    }
}

pub struct CiRunnerWatches<S: CiRunnerSnapshot> {
    discovered_runners: Vec<DiscoveredCiRunner<S::StreamInputs>>,
    pub runners: BTreeMap<String, SubscribedSnapshot<S>>,
}

impl<S: CiRunnerSnapshot> Default for CiRunnerWatches<S> {
    fn default() -> Self {
        Self {
            discovered_runners: Vec::new(),
            runners: BTreeMap::new(),
        }
    }
}

impl<S: CiRunnerSnapshot> CiRunnerWatches<S> {
    pub fn subscription<Message: Send + 'static>(
        &self,
        delivered: fn(String, SnapshotFetch<S>) -> Message,
    ) -> Subscription<Message> {
        Subscription::batch(self.discovered_runners.iter().map(|discovered| {
            snapshot_subscription::<S>(discovered.watch.clone())
                .with((discovered.label.clone(), delivered))
                .map(|((label, delivered), fetch)| delivered(label, fetch))
        }))
    }

    pub fn adopt_discovered(&mut self, services: &DiscoveredSystemdServices) {
        let discovered_runners: Vec<DiscoveredCiRunner<S::StreamInputs>> =
            services.discovered(S::discovered).collect();
        self.runners.retain(|runner_label, _| {
            discovered_runners
                .iter()
                .any(|discovered| &discovered.label == runner_label)
        });
        self.discovered_runners = discovered_runners;
    }

    pub fn receive(&mut self, runner_label: String, delivery: SnapshotFetch<S>, clock: Clock) {
        self.runners
            .entry(runner_label)
            .or_default()
            .receive(delivery, clock);
    }

    pub fn delivered_runners(&self) -> impl Iterator<Item = WatchedCiRunner<'_>> {
        self.discovered_runners.iter().filter_map(|discovered| {
            let runner = self
                .runners
                .get(&discovered.label)
                .and_then(SubscribedSnapshot::get)?
                .runner();
            Some(WatchedCiRunner {
                kind: S::KIND,
                runner_label: discovered.label.as_str(),
                runner,
            })
        })
    }
}
