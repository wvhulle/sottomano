use std::collections::BTreeMap;

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{
        background_work::{SourceDelivery, push_polled_subscription},
        clock::Clock,
    },
    hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::{
    PushPolledSource,
    ci_runner_tasks::{
        CiRunnerTasks, forgejo_runner_tasks::ForgejoRunnerTasksSource,
        systemd_service_runner_discovery::DiscoveredCiRunner,
        woodpecker_agent_tasks::WoodpeckerAgentTasksSource,
    },
    system_protocol_clients::journal_follow::JournalFollowError,
    systemd_units_journal::{SystemdUnitScope, service_commands::ServiceCommand},
};

use super::{
    CiRunnerKind,
    ci_task::{RunnerSourceValue, WatchedCiRunner},
    discovered_systemd_services::DiscoveredSystemdServices,
};

pub trait CiRunnerSnapshot: PushPolledSource<SourceError = JournalFollowError> {
    const KIND: CiRunnerKind;

    fn runner(value: &Self::Value) -> &CiRunnerTasks;

    fn runner_source_value(latest: &LatestSourceValue<Self>) -> RunnerSourceValue<'_>;

    fn discovered(
        scope: SystemdUnitScope,
        command: &ServiceCommand,
    ) -> Option<DiscoveredCiRunner<Self>>;
}

impl CiRunnerSnapshot for WoodpeckerAgentTasksSource {
    const KIND: CiRunnerKind = CiRunnerKind::Woodpecker;

    fn runner(value: &Self::Value) -> &CiRunnerTasks {
        &value.runner
    }

    fn runner_source_value(latest: &LatestSourceValue<Self>) -> RunnerSourceValue<'_> {
        RunnerSourceValue::Woodpecker(latest)
    }

    fn discovered(
        scope: SystemdUnitScope,
        command: &ServiceCommand,
    ) -> Option<DiscoveredCiRunner<Self>> {
        WoodpeckerAgentTasksSource::discovered(scope, command)
    }
}

impl CiRunnerSnapshot for ForgejoRunnerTasksSource {
    const KIND: CiRunnerKind = CiRunnerKind::Forgejo;

    fn runner(value: &Self::Value) -> &CiRunnerTasks {
        &value.runner
    }

    fn runner_source_value(latest: &LatestSourceValue<Self>) -> RunnerSourceValue<'_> {
        RunnerSourceValue::Forgejo(latest)
    }

    fn discovered(
        scope: SystemdUnitScope,
        command: &ServiceCommand,
    ) -> Option<DiscoveredCiRunner<Self>> {
        ForgejoRunnerTasksSource::discovered(scope, command)
    }
}

pub struct CiRunnerWatches<S: CiRunnerSnapshot> {
    discovered_runners: Vec<DiscoveredCiRunner<S>>,
    pub runners: BTreeMap<String, LatestSourceValue<S>>,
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
        delivered: fn(String, SourceDelivery<S>) -> Message,
    ) -> Subscription<Message> {
        Subscription::batch(self.discovered_runners.iter().map(|discovered| {
            push_polled_subscription(discovered.source.clone())
                .with((discovered.label.clone(), delivered))
                .map(|((label, delivered), fetch)| delivered(label, fetch))
        }))
    }

    pub fn adopt_discovered(&mut self, services: &DiscoveredSystemdServices) {
        let discovered_runners: Vec<DiscoveredCiRunner<S>> =
            services.discovered(S::discovered).collect();
        self.runners.retain(|runner_label, _| {
            discovered_runners
                .iter()
                .any(|discovered| &discovered.label == runner_label)
        });
        self.discovered_runners = discovered_runners;
    }

    pub fn receive(&mut self, runner_label: String, delivery: SourceDelivery<S>, clock: Clock) {
        self.runners
            .entry(runner_label)
            .or_default()
            .receive_push_polled(delivery, clock);
    }

    pub fn delivered_runners(&self) -> impl Iterator<Item = WatchedCiRunner<'_>> {
        self.discovered_runners.iter().filter_map(|discovered| {
            let latest = self.runners.get(&discovered.label)?;
            Some(WatchedCiRunner {
                kind: S::KIND,
                runner_label: discovered.label.as_str(),
                runner: S::runner(latest.get()?),
                source: S::runner_source_value(latest),
            })
        })
    }
}
